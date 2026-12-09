//! 相容既有單站 Rust 呼叫端，重用同一個服務管理入口。
use super::{AddError, Charger, ManagementError, Simulator};
use crate::config::{ChargerGroup, Config};
use crate::ocpp_log::OcppLog;
use std::sync::Arc;
/// 舊單場站 Rust 入口，委派給同一套服務管理流程。
#[derive(Debug)]
pub struct Station {
    simulator: Arc<Simulator>,
    id: String,
    pub log: Arc<OcppLog>,
}

impl Station {
    /// 啟動恰好一站的舊設定。
    ///
    /// # Errors
    /// 站數不是一站、設定不合法或超額。
    pub async fn start(config: Config) -> Result<Self, AddError> {
        if config.sites.len() != 1 {
            return Err(ManagementError::SiteRequired);
        }
        let id = config.sites[0].id.clone();
        let simulator = Simulator::start(config).await?;
        Ok(Self {
            id,
            log: simulator.log.clone(),
            simulator,
        })
    }

    /// 新增設備。
    ///
    /// # Errors
    /// 設定不合法、超額或服務關閉。
    pub async fn add(&self, group: &ChargerGroup) -> Result<Vec<String>, AddError> {
        self.simulator.add(Some(&self.id), group.clone()).await
    }

    /// 移除設備；不存在時回 false，回收異常會留下 log。
    pub async fn remove(&self, id: &str) -> bool {
        match self.simulator.remove(id).await {
            Ok(()) => true,
            Err(ManagementError::UnknownCharger) => false,
            Err(error) => {
                tracing::error!(%error, "移除設備失敗");
                false
            }
        }
    }

    /// 場站設備清單。
    pub fn chargers(&self) -> Vec<Charger> {
        self.simulator.chargers()
    }
    /// 查詢設備。
    pub fn find(&self, id: &str) -> Option<Charger> {
        self.simulator.find(id)
    }
    /// 回收此服務全部設備。
    pub async fn shutdown(&self) {
        self.simulator.shutdown().await;
    }
}
