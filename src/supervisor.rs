//! 建立、監看與移除場站內的樁。
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::charger::actor::{self, ChargerHandle};
use crate::charger::session::Profile;
use crate::config::{ChargerGroup, Config, ConfigError, MAX_CHARGERS};
use crate::ocpp_log::OcppLog;

/// 關閉樁時等待送出 close frame 的上限。
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// 一支執行中的樁：規格加上操作入口。
#[derive(Debug, Clone)]
pub struct Charger {
    pub id: String,
    pub url: String,
    pub spec: ChargerGroup,
    pub handle: ChargerHandle,
    number: usize,
    /// 樁的 Task 結束後，發送端會被丟棄。
    running: watch::Receiver<()>,
}

/// 無法新增樁的原因。
#[derive(Debug, thiserror::Error)]
pub enum AddError {
    #[error(transparent)]
    Invalid(#[from] ConfigError),
    #[error("場站最多 {MAX_CHARGERS} 支樁")]
    Full,
}

/// 執行中的場站。樁的清單可以增減，但每支樁的狀態仍只屬於自己的 Task。
#[derive(Debug)]
pub struct Station {
    config: Config,
    /// 依編號排列；鎖只在讀取或修改清單時短暫持有，不跨 `.await`。
    chargers: RwLock<Vec<Charger>>,
    pub log: Arc<OcppLog>,
}

impl Station {
    /// 依設定啟動所有樁，速度由 `ramp_up_per_second` 控制。
    ///
    /// # Errors
    /// 設定內的樁不合法或超過上限；[`Config::parse`] 已驗證過的設定不會發生。
    pub async fn start(config: Config) -> Result<Self, AddError> {
        let groups = config.station.chargers.clone();
        let station = Self {
            config,
            chargers: RwLock::default(),
            log: Arc::default(),
        };
        for group in &groups {
            station.add(group).await?;
        }
        Ok(station)
    }

    /// 新增 `group.count` 支樁並回傳 ID，使用最小的可用編號。重新啟動後不保留。
    ///
    /// # Errors
    /// 規格不合法，或新增後會超過樁數上限；此時不會新增任何樁。
    pub async fn add(&self, group: &ChargerGroup) -> Result<Vec<String>, AddError> {
        group.validate()?;
        if group.count > MAX_CHARGERS.saturating_sub(self.read().len()) {
            return Err(AddError::Full);
        }
        let pause = Duration::from_secs(1) / self.config.simulation.ramp_up_per_second;
        let mut ids = Vec::new();
        for _ in 0..group.count {
            if !self.read().is_empty() {
                sleep(pause).await;
            }
            ids.push(self.spawn(group)?);
        }
        Ok(ids)
    }

    /// 移除一支樁並等待它斷線；找不到時回傳 `false`。只影響模擬器，不會刪除 CSMS 的資料。
    pub async fn remove(&self, id: &str) -> bool {
        let removed = {
            let mut chargers = self.write();
            let index = chargers.iter().position(|charger| charger.id == id);
            index.map(|index| chargers.remove(index))
        };
        match removed {
            Some(charger) => {
                stop(vec![charger]).await;
                true
            }
            None => false,
        }
    }

    /// 關閉所有樁。
    pub async fn shutdown(&self) {
        let chargers = std::mem::take(&mut *self.write());
        stop(chargers).await;
    }

    /// 目前所有樁的清單。
    pub fn chargers(&self) -> Vec<Charger> {
        self.read().clone()
    }

    pub fn find(&self, id: &str) -> Option<Charger> {
        self.read().iter().find(|charger| charger.id == id).cloned()
    }

    fn spawn(&self, spec: &ChargerGroup) -> Result<String, AddError> {
        let mut chargers = self.write();
        if chargers.len() >= MAX_CHARGERS {
            return Err(AddError::Full);
        }
        // 清單依編號排序，第一個「編號不等於位置 + 1」的地方就是空號。
        let index = (0..chargers.len())
            .find(|&index| chargers[index].number != index + 1)
            .unwrap_or(chargers.len());
        let number = index + 1;
        let id = format!("{}-CP{number:03}", self.config.station.id);
        let base_url = self.config.simulation.csms_url.trim_end_matches('/');
        let url = format!("{base_url}/{id}");
        let profile = Profile {
            vendor: spec.vendor.clone(),
            model: spec.model.clone(),
            connectors: spec.connectors,
            default_heartbeat: Duration::from_secs(self.config.station.heartbeat_interval.into()),
        };
        // 每支樁用不同 seed，重連 jitter 才會錯開。
        let seed = self.config.simulation.seed.wrapping_add(index as u64);
        let (handle, task) = actor::spawn(&id, url.clone(), seed, profile, self.log.clone());
        let charger = Charger {
            running: watch_task(id.clone(), task),
            spec: spec.clone(),
            id: id.clone(),
            url,
            handle,
            number,
        };
        chargers.insert(index, charger);
        Ok(id)
    }

    /// 清單的修改都是單一步驟，panic 不會留下半套資料，因此忽略 poison。
    fn read(&self) -> RwLockReadGuard<'_, Vec<Charger>> {
        self.chargers.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Vec<Charger>> {
        self.chargers
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// 單支樁 panic 時留下紀錄，其他樁不受影響。
fn watch_task(id: String, task: JoinHandle<()>) -> watch::Receiver<()> {
    let (running, receiver) = watch::channel(());
    tokio::spawn(async move {
        if let Err(error) = task.await {
            tracing::error!(charge_point_id = id, %error, "樁的 Task 異常結束");
        }
        drop(running);
    });
    receiver
}

/// 丟棄操作入口讓樁自行結束，並等待到期限為止。
async fn stop(chargers: Vec<Charger>) {
    let running: Vec<_> = chargers
        .into_iter()
        .map(|charger| charger.running)
        .collect();
    let finished = async {
        for mut receiver in running {
            while receiver.changed().await.is_ok() {}
        }
    };
    if timeout(SHUTDOWN_TIMEOUT, finished).await.is_err() {
        tracing::warn!("部分樁未在期限內關閉");
    }
}
