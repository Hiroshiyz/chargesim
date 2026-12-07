//! 場站設定檔（PRD §3.1）的解析與驗證。未知欄位視為錯誤，避免打錯字卻被忽略。
use std::net::SocketAddr;

use serde::{Deserialize, Serialize};

/// PRD §3.6：單一場站的樁數上限。
const MAX_CHARGERS: usize = 50;
/// OCPP 1.6 BootNotification 的廠牌與型號長度上限。
const MAX_NAME_CHARS: usize = 20;

/// 設定檔無法使用的原因，訊息會指出欄位名稱。
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("設定檔格式錯誤：{0}")]
    Parse(#[from] toml::de::Error),
    #[error("{field}：{reason}")]
    Invalid {
        field: &'static str,
        reason: &'static str,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub simulation: Simulation,
    #[serde(default)]
    pub api: Api,
    pub station: Station,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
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
pub struct Station {
    pub id: String,
    /// 秒；CSMS 接受註冊卻沒有給正數 interval 時使用。
    pub heartbeat_interval: u32,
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
        config.simulation.validate()?;
        config.station.validate()?;
        Ok(config)
    }
}

impl Simulation {
    fn validate(&self) -> Result<(), ConfigError> {
        check(
            self.csms_url.starts_with("ws://"),
            "simulation.csms_url",
            "目前只支援 ws://（wss:// 尚未實作）",
        )?;
        check(
            !self.csms_url.contains(['?', '#', '@']),
            "simulation.csms_url",
            "不可包含帳密、查詢參數或 #",
        )?;
        check(
            self.ramp_up_per_second > 0,
            "simulation.ramp_up_per_second",
            "必須大於 0",
        )
    }
}

impl Station {
    /// 依設定順序列出每支樁的 Charge Point ID 與規格；同一份設定永遠產生相同 ID。
    pub fn charge_points(&self) -> impl Iterator<Item = (String, &ChargerGroup)> {
        self.chargers
            .iter()
            .flat_map(|group| std::iter::repeat_n(group, group.count))
            .zip(1..)
            .map(|(group, number)| (format!("{}-CP{number:03}", self.id), group))
    }

    fn validate(&self) -> Result<(), ConfigError> {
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
            (1..=MAX_CHARGERS).contains(&total),
            "station.chargers",
            "樁數總和必須是 1 到 50",
        )
    }
}

impl ChargerGroup {
    fn validate(&self) -> Result<(), ConfigError> {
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

fn check(valid: bool, field: &'static str, reason: &'static str) -> Result<(), ConfigError> {
    if valid {
        Ok(())
    } else {
        Err(ConfigError::Invalid { field, reason })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../station.example.toml");

    #[test]
    fn example_mixes_ac_and_dc_with_stable_ids() -> Result<(), ConfigError> {
        let config = Config::parse(EXAMPLE)?;
        let chargers: Vec<_> = config
            .station
            .charge_points()
            .map(|(id, group)| (id, group.kind, group.connectors))
            .collect();
        assert_eq!(
            chargers,
            [
                ("TW-SIM-ST001-CP001".to_owned(), PowerKind::Ac, 1),
                ("TW-SIM-ST001-CP002".to_owned(), PowerKind::Dc, 2),
            ]
        );
        Ok(())
    }

    /// BN-10：不合法的設定在連線前就被擋下，並指出欄位。
    #[test]
    fn invalid_values_name_the_field() {
        let cases = [
            ("ws://", "wss://", "simulation.csms_url"),
            (
                "ramp_up_per_second = 5",
                "ramp_up_per_second = 0",
                "simulation.ramp_up_per_second",
            ),
            ("TW-SIM-ST001", "TW/SIM", "station.id"),
            (
                "heartbeat_interval = 300",
                "heartbeat_interval = 0",
                "station.heartbeat_interval",
            ),
            ("count = 1", "count = 26", "station.chargers"),
            (
                "connectors = 2",
                "connectors = 0",
                "station.chargers.connectors",
            ),
            (
                "\"ChargeSim\"",
                "\"123456789012345678901\"",
                "station.chargers.vendor",
            ),
        ];
        for (from, to, expected) in cases {
            let text = EXAMPLE.replace(from, to);
            assert_ne!(text, EXAMPLE, "範例缺少 {from}");
            match Config::parse(&text) {
                Err(ConfigError::Invalid { field, .. }) => assert_eq!(field, expected),
                other => panic!("{expected}: {other:?}"),
            }
        }
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let text = EXAMPLE.replace("seed = 42", "seed = 42\nsead = 1");
        assert!(matches!(Config::parse(&text), Err(ConfigError::Parse(_))));
    }
}
