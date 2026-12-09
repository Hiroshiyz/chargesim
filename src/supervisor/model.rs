//! 管理層資料與 API 輸入；設備狀態仍只從 ChargerHandle 讀取。
use serde::{Deserialize, Serialize};

use crate::charger::actor::ChargerHandle;
use crate::config::{ChargerGroup, ConfigError};

/// 一支已設定的樁，停止時仍保留最後快照與規格。
#[derive(Debug, Clone)]
pub struct Charger {
    pub id: String,
    pub site_id: String,
    pub url: String,
    pub csms_url: String,
    pub heartbeat_interval: u32,
    pub spec: ChargerGroup,
    pub handle: ChargerHandle,
    pub(super) stopped: bool,
    pub(super) stopping: bool,
}

/// Runtime 狀態，與網路／OCPP 註冊狀態分開。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeState {
    Running,
    Stopped,
    Failed,
    Stopping,
}

impl Charger {
    /// 狀態處理意外結束時回報 failed。
    pub fn runtime_state(&self) -> RuntimeState {
        if self.stopping {
            RuntimeState::Stopping
        } else if self.stopped {
            RuntimeState::Stopped
        } else if self.handle.is_running() {
            RuntimeState::Running
        } else {
            RuntimeState::Failed
        }
    }
}

/// 場站 metadata 與只讀設備清單。
#[derive(Debug, Clone)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    pub heartbeat_interval: u32,
    pub chargers: Vec<Charger>,
    pub stopping: bool,
}

/// 場站更新只允許 metadata，不更改識別。
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitePatch {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// 單樁規格只在 Runtime 停止後修改；缺席欄位保持原值。
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargerPatch {
    pub kind: Option<crate::config::PowerKind>,
    pub connectors: Option<usize>,
    pub connector_type: Option<String>,
    pub max_power_kw: Option<f64>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub csms_url: Option<String>,
    pub heartbeat_interval: Option<u32>,
}

impl ChargerPatch {
    /// 在副本套用並驗證，失敗時原設備設定不受影響。
    ///
    /// # Errors
    /// 規格、Heartbeat 或 URL 不合法。
    pub(super) fn apply(self, charger: &mut Charger) -> Result<(), ConfigError> {
        macro_rules! update {
            ($($field:ident),*) => { $(if let Some(value) = self.$field { charger.spec.$field = value; })* };
        }
        update!(
            kind,
            connectors,
            connector_type,
            max_power_kw,
            vendor,
            model
        );
        if let Some(url) = self.csms_url {
            crate::config::validate_url(&url)?;
            charger.csms_url = url.trim_end_matches('/').to_owned();
            charger.url = format!("{}/{}", charger.csms_url, charger.id);
        }
        if let Some(interval) = self.heartbeat_interval {
            if interval == 0 {
                return Err(ConfigError::Invalid {
                    field: "heartbeat_interval",
                    reason: "必須大於 0",
                });
            }
            charger.heartbeat_interval = interval;
        }
        charger.spec.validate()
    }
}

/// Runtime 啟停或網路操作；不是交易的 Start／Stop。
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Start,
    Stop,
    Connect,
    Disconnect,
}

/// 批次操作逐樁回報，部分失敗不隱藏其他結果。
#[derive(Debug, Serialize)]
pub struct CommandResult {
    pub id: String,
    pub success: bool,
    pub error: Option<String>,
}
