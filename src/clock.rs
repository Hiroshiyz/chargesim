//! 唯一讀取系統時間的地方；業務邏輯只接收 [`Now`]，測試才能控制時間。
use std::time::Instant;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};

use crate::ocpp::types::Timestamp;

/// 同一時刻的兩種時間：`mono` 用來計算期限，`utc` 用來填 OCPP timestamp。
#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub mono: Instant,
    pub utc: DateTime<Utc>,
}

impl Now {
    /// 讀取目前時間。`mono` 取自 Tokio，因此會跟著 `tokio::time::pause()` 暫停。
    pub fn read() -> Self {
        Self {
            mono: tokio::time::Instant::now().into_std(),
            utc: Utc::now(),
        }
    }
}

/// 以 CSMS 的 `currentTime` 校正的協定時鐘。只記錄差值，不修改系統時間。
#[derive(Debug, Default)]
pub struct ProtocolClock {
    offset: TimeDelta,
}

impl ProtocolClock {
    /// 記錄 CSMS 時間與本機時間的差。
    pub fn sync(&mut self, server: &Timestamp, local: DateTime<Utc>) {
        match DateTime::parse_from_rfc3339(server.as_str()) {
            Ok(time) => self.offset = time.with_timezone(&Utc) - local,
            Err(error) => tracing::warn!(%error, "無法解析 CSMS 時間，保留原本的校正值"),
        }
    }

    /// 把本機時間換算成校正後的 OCPP timestamp；超出可表示範圍時回傳 `None`。
    pub fn timestamp(&self, local: DateTime<Utc>) -> Option<Timestamp> {
        let time = local.checked_add_signed(self.offset)?;
        Timestamp::try_from(time.to_rfc3339_opts(SecondsFormat::Millis, true)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_shifts_timestamps_by_server_offset() -> Result<(), Box<dyn std::error::Error>> {
        let local: DateTime<Utc> = "2026-12-04T00:00:00Z".parse()?;
        let mut clock = ProtocolClock::default();
        clock.sync(
            &Timestamp::try_from("2026-12-04T08:00:05+08:00".to_owned())?,
            local,
        );
        let shifted = clock.timestamp(local).ok_or("timestamp out of range")?;
        assert_eq!(shifted.as_str(), "2026-12-04T00:00:05.000Z");
        Ok(())
    }
}
