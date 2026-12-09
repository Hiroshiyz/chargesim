//! 場站設定檔（PRD §3.1）的解析與驗證。未知欄位視為錯誤，避免打錯字卻被忽略。
use std::net::SocketAddr;

use serde::{Deserialize, Serialize};

/// PRD §3.6：全服務的樁數上限。
pub const MAX_CHARGERS: usize = 50;
/// OCPP 1.6 BootNotification 的廠牌與型號長度上限。
const MAX_NAME_CHARS: usize = 20;

/// 設定檔無法使用的原因，訊息會指出欄位名稱。
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("設定檔格式錯誤：{0}")]
    Parse(#[from] toml::de::Error),
    #[error("場站 {site_id}：{source}")]
    Site {
        site_id: String,
        #[source]
        source: Box<ConfigError>,
    },
    #[error("{field}：{reason}")]
    Invalid {
        field: &'static str,
        reason: &'static str,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "RawConfig")]
/// 已正規化的服務設定；舊 station 格式轉為一個 Site。
pub struct Config {
    pub simulation: Simulation,
    pub api: Api,
    pub sites: Vec<Station>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    simulation: Simulation,
    #[serde(default)]
    api: Api,
    station: Option<Station>,
    sites: Option<Vec<Station>>,
}

impl TryFrom<RawConfig> for Config {
    type Error = ConfigError;

    fn try_from(raw: RawConfig) -> Result<Self, Self::Error> {
        let sites = match (raw.station, raw.sites) {
            (Some(site), None) => {
                check(
                    !site.chargers.is_empty(),
                    "station.chargers",
                    "至少需要一支樁",
                )?;
                vec![site]
            }
            (None, Some(sites)) => sites,
            _ => {
                return Err(ConfigError::Invalid {
                    field: "sites",
                    reason: "station 與 sites 必須擇一，不能混用",
                });
            }
        };
        Ok(Self {
            simulation: raw.simulation,
            api: raw.api,
            sites,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
/// 全服務共用的連線預設、亂數 seed 與啟動速率。
pub struct Simulation {
    pub seed: u64,
    pub csms_url: String,
    pub ramp_up_per_second: u32,
}

/// 控制 API 與網頁介面的監聽位址；預設只開放本機。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Api {
    pub listen: SocketAddr,
}

impl Default for Api {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 8090)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
/// Site 的設定資料；Rust 名稱沿用舊 Station。
pub struct Station {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// 秒；CSMS 接受註冊卻沒有給正數 interval 時使用。
    pub heartbeat_interval: u32,
    #[serde(default)]
    pub chargers: Vec<ChargerGroup>,
}

/// 一組規格相同的樁。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargerGroup {
    pub kind: PowerKind,
    pub count: usize,
    pub connectors: usize,
    pub connector_type: String,
    pub max_power_kw: f64,
    pub vendor: String,
    pub model: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PowerKind {
    Ac,
    Dc,
}

impl Config {
    /// 解析 TOML 並驗證所有欄位。
    ///
    /// # Errors
    /// TOML 格式錯誤、有未知欄位，或欄位值超出範圍。
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    /// 驗證整個服務；所有驗證必須在建立任何 WebSocket 前完成。
    ///
    /// # Errors
    /// 場站 ID 重複、設定不合法或全服務超過 50 支。
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.simulation.validate()?;
        let mut ids = std::collections::HashSet::new();
        let mut total = 0_usize;
        for site in &self.sites {
            check(ids.insert(&site.id), "sites.id", "場站 ID 不可重複")?;
            let result = site.validate();
            if self.sites.len() > 1 {
                result.map_err(|source| ConfigError::Site {
                    site_id: site.id.clone(),
                    source: Box::new(source),
                })?;
            } else {
                result?;
            }
            total = total.saturating_add(
                site.chargers
                    .iter()
                    .fold(0_usize, |n, g| n.saturating_add(g.count)),
            );
        }
        check(
            total <= MAX_CHARGERS,
            "station.chargers",
            "全服務最多 50 支樁",
        )
    }
}

impl Simulation {
    fn validate(&self) -> Result<(), ConfigError> {
        validate_url(&self.csms_url)?;
        check(
            self.ramp_up_per_second > 0,
            "simulation.ramp_up_per_second",
            "必須大於 0",
        )
    }
}

impl Station {
    /// 驗證場站識別、Heartbeat 與所有設備規格，允許空站。
    ///
    /// # Errors
    /// 欄位不合法或站內設備數已超過服務上限。
    pub fn validate(&self) -> Result<(), ConfigError> {
        let valid_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        check(
            !self.id.is_empty() && self.id.chars().all(valid_char),
            "station.id",
            "只能使用英數字與 - _ .",
        )?;
        check(
            self.heartbeat_interval > 0,
            "station.heartbeat_interval",
            "必須大於 0",
        )?;
        for group in &self.chargers {
            group.validate()?;
        }
        let total = self
            .chargers
            .iter()
            .fold(0_usize, |sum, group| sum.saturating_add(group.count));
        check(
            total <= MAX_CHARGERS,
            "station.chargers",
            "樁數總和必須是 0 到 50",
        )
    }
}

impl ChargerGroup {
    /// 檢查單一組的欄位；場站總數由呼叫端檢查。
    ///
    /// # Errors
    /// 欄位值超出範圍。
    pub fn validate(&self) -> Result<(), ConfigError> {
        let valid_name = |name: &str| (1..=MAX_NAME_CHARS).contains(&name.chars().count());
        check(self.count > 0, "station.chargers.count", "必須大於 0")?;
        check(
            (1..=10).contains(&self.connectors),
            "station.chargers.connectors",
            "必須是 1 到 10",
        )?;
        check(
            self.max_power_kw.is_finite() && self.max_power_kw > 0.0,
            "station.chargers.max_power_kw",
            "必須大於 0",
        )?;
        check(
            valid_name(&self.vendor),
            "station.chargers.vendor",
            "必須是 1 到 20 個字元",
        )?;
        check(
            valid_name(&self.model),
            "station.chargers.model",
            "必須是 1 到 20 個字元",
        )
    }
}

/// 驗證支援的 CSMS base URL，不含 Identity。
///
/// # Errors
/// URL 格式、協定或認證欄位不支援。
pub fn validate_url(url: &str) -> Result<(), ConfigError> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    check(
        url.starts_with("ws://"),
        "simulation.csms_url",
        "目前只支援 ws://",
    )?;
    check(
        !url.contains(['?', '#', '@']),
        "simulation.csms_url",
        "不可包含帳密、查詢參數或 #",
    )?;
    check(
        url.into_client_request().is_ok(),
        "simulation.csms_url",
        "WebSocket URL 不合法",
    )
}

fn check(valid: bool, field: &'static str, reason: &'static str) -> Result<(), ConfigError> {
    if valid {
        Ok(())
    } else {
        Err(ConfigError::Invalid { field, reason })
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
