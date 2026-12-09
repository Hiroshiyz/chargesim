//! 單一服務管理多場站；管理命令排隊執行，快照鎖不跨 await。
mod legacy;
mod lifecycle;
mod manager;
mod model;
mod runtime;

use std::sync::{Arc, PoisonError, RwLock};

use tokio::sync::{mpsc, oneshot, watch};

use crate::charger::actor::{ChargerCommand, ControlError};
use crate::config::{ChargerGroup, Config, ConfigError, Station as SiteConfig};
use crate::ocpp_log::OcppLog;
use manager::{Manager, Mutation, Outcome, Request};
pub use model::{Charger, ChargerPatch, CommandResult, Operation, RuntimeState, Site, SitePatch};

/// 管理操作的失敗原因。
#[derive(Debug, thiserror::Error)]
pub enum ManagementError {
    #[error(transparent)]
    Invalid(#[from] ConfigError),
    #[error("全服務最多 50 支樁")]
    Full,
    #[error("找不到場站")]
    UnknownSite,
    #[error("找不到這支樁")]
    UnknownCharger,
    #[error("場站 ID 已存在")]
    DuplicateSite,
    #[error("請指定目標場站")]
    SiteRequired,
    #[error("請先停止 Runtime 再修改設備")]
    MustStop,
    #[error("服務正在關閉")]
    Closing,
    #[error("Runtime 關閉逾時，已強制回收")]
    Timeout,
    #[error("設備命令回覆逾時")]
    CommandTimeout,
    #[error("Runtime 異常：{0}")]
    Task(String),
    #[error(transparent)]
    Control(#[from] ControlError),
}

/// 舊單站介面的錯誤型別別名。
pub type AddError = ManagementError;

/// 服務入口。管理工作經有界佇列交給單一擁有者；HTTP 取消不會中斷已接收的修改。
#[derive(Debug)]
pub struct Simulator {
    commands: mpsc::Sender<Request>,
    sites: Arc<RwLock<Vec<Site>>>,
    done: watch::Receiver<bool>,
    closing: std::sync::atomic::AtomicBool,
    pub log: Arc<OcppLog>,
}

impl Simulator {
    /// 驗證整份設定，啟動各站設備，並建立管理工作迴圈。
    ///
    /// # Errors
    /// 設定不合法或超過全服務額度。
    pub async fn start(config: Config) -> Result<Arc<Self>, ManagementError> {
        config.validate()?;
        let sites = Arc::new(RwLock::default());
        let log: Arc<OcppLog> = Arc::default();
        let mut manager = Manager::new(config.simulation, sites.clone(), log.clone());
        for site in config.sites {
            manager.create(site).await?;
        }
        let (commands, receiver) = mpsc::channel(64);
        let (done_tx, done) = watch::channel(false);
        tokio::spawn(async move {
            manager.run(receiver).await;
            done_tx.send_replace(true);
        });
        Ok(Arc::new(Self {
            commands,
            sites,
            done,
            closing: false.into(),
            log,
        }))
    }

    /// 場站清單快照；設備狀態透過各自 Handle 即時讀取。
    pub fn sites(&self) -> Vec<Site> {
        self.sites
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// 全服務設備清單。
    pub fn chargers(&self) -> Vec<Charger> {
        self.sites()
            .into_iter()
            .flat_map(|site| site.chargers)
            .collect()
    }

    /// 依全域唯一的 Charger ID 查詢。
    pub fn find(&self, id: &str) -> Option<Charger> {
        self.chargers().into_iter().find(|charger| charger.id == id)
    }

    /// 建立場站，允許空設備清單。
    ///
    /// # Errors
    /// ID 重複、設定不合法、超額或服務關閉。
    pub async fn create_site(&self, site: SiteConfig) -> Result<(), ManagementError> {
        self.request(Mutation::Create(site)).await.map(|_| ())
    }

    /// 修改場站名稱與描述。
    ///
    /// # Errors
    /// 場站不存在或服務關閉。
    pub async fn update_site(&self, id: &str, patch: SitePatch) -> Result<(), ManagementError> {
        self.request(Mutation::UpdateSite(id.to_owned(), patch))
            .await
            .map(|_| ())
    }

    /// 關閉並移除場站設備；不刪除 CSMS 資料。
    ///
    /// # Errors
    /// 場站不存在、關閉異常或服務關閉。
    pub async fn remove_site(&self, id: &str) -> Result<(), ManagementError> {
        self.request(Mutation::RemoveSite(id.to_owned()))
            .await
            .map(|_| ())
    }

    /// 在指定站新增一組設備；None 僅在恰有一站時可用。
    ///
    /// # Errors
    /// 目標站不明、設定不合法、超額或服務關閉。
    pub async fn add(
        &self,
        site: Option<&str>,
        group: ChargerGroup,
    ) -> Result<Vec<String>, ManagementError> {
        match self
            .request(Mutation::Add(site.map(str::to_owned), group))
            .await?
        {
            Outcome::Ids(ids) => Ok(ids),
            _ => Err(ManagementError::Task("新增設備結果不符".into())),
        }
    }

    /// 移除設備並等待 Runtime 回收。
    ///
    /// # Errors
    /// 設備不存在、回收異常或服務關閉。
    pub async fn remove(&self, id: &str) -> Result<(), ManagementError> {
        self.request(Mutation::Remove(id.to_owned()))
            .await
            .map(|_| ())
    }

    /// 僅在停止後，原子套用單樁設定。
    ///
    /// # Errors
    /// 尚未停止、設定不合法、設備不存在或服務關閉。
    pub async fn update_charger(
        &self,
        id: &str,
        patch: ChargerPatch,
    ) -> Result<(), ManagementError> {
        self.request(Mutation::UpdateCharger(id.to_owned(), patch))
            .await
            .map(|_| ())
    }

    /// 執行單樁 Runtime 或連線操作。
    ///
    /// # Errors
    /// 設備不存在、Runtime 異常、命令失敗或服務關閉。
    pub async fn operate(&self, id: &str, operation: Operation) -> Result<(), ManagementError> {
        self.request(Mutation::Operate(id.to_owned(), operation))
            .await
            .map(|_| ())
    }

    /// 只操作指定站的設備，回報逐樁結果。
    ///
    /// # Errors
    /// 場站不存在或服務關閉。
    pub async fn batch(
        &self,
        site: &str,
        operation: Operation,
    ) -> Result<Vec<CommandResult>, ManagementError> {
        match self
            .request(Mutation::Batch(site.to_owned(), operation))
            .await?
        {
            Outcome::Batch(results) => Ok(results),
            _ => Err(ManagementError::Task("批次結果不符".into())),
        }
    }

    /// 直接投遞設備命令，不阻塞其他樁的狀態或網路處理。
    ///
    /// # Errors
    /// 設備不存在、服務關閉、命令失敗或逾時。
    pub async fn send(&self, id: &str, command: ChargerCommand) -> Result<(), ManagementError> {
        if self.is_closing() {
            return Err(ManagementError::Closing);
        }
        let charger = self.find(id).ok_or(ManagementError::UnknownCharger)?;
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            charger.handle.send(command),
        )
        .await
        .map_err(|_| ManagementError::CommandTimeout)??;
        Ok(())
    }

    /// 拒絕新工作，回收全部設備與管理迴圈。
    pub async fn shutdown(&self) {
        if !self.closing.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let commands = self.commands.clone();
            tokio::spawn(async move {
                let (reply, _) = oneshot::channel();
                if commands
                    .send(Request {
                        mutation: Mutation::Shutdown,
                        reply,
                    })
                    .await
                    .is_err()
                {
                    tracing::debug!("管理迴圈已結束");
                }
            });
        }
        let mut done = self.done.clone();
        if done.wait_for(|finished| *finished).await.is_err() {
            tracing::error!("管理迴圈異常結束");
        }
    }

    fn is_closing(&self) -> bool {
        self.closing.load(std::sync::atomic::Ordering::SeqCst)
    }

    async fn request(&self, mutation: Mutation) -> Result<Outcome, ManagementError> {
        if self.is_closing() {
            return Err(ManagementError::Closing);
        }
        let (reply, result) = oneshot::channel();
        self.commands
            .send(Request { mutation, reply })
            .await
            .map_err(|_| ManagementError::Closing)?;
        result.await.map_err(|_| ManagementError::Closing)?
    }
}

pub use legacy::Station;
