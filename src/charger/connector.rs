//! 槍口狀態機（PRD §3.3 的 M1 子集）。純邏輯，不依賴 Tokio 或網路。
use crate::ocpp::status_notification::ChargePointStatus;

/// 模擬現場發生在槍口上的事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorEvent {
    Plug,
    Unplug,
    Fault,
    ClearFault,
}

/// 目前狀態不允許這個事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{status:?} 狀態不能執行 {event:?}")]
pub struct InvalidTransition {
    pub status: ChargePointStatus,
    pub event: ConnectorEvent,
}

/// 回傳事件發生後的新狀態。
///
/// 故障排除一律回到 Available（PRD §3.3），視同車輛已離開。
///
/// # Errors
/// 目前狀態不允許該事件時回傳 [`InvalidTransition`]。
pub fn next_status(
    status: ChargePointStatus,
    event: ConnectorEvent,
) -> Result<ChargePointStatus, InvalidTransition> {
    use ChargePointStatus::{Available, Faulted, Preparing};
    match (status, event) {
        (Available, ConnectorEvent::Plug) => Ok(Preparing),
        (Preparing, ConnectorEvent::Unplug) => Ok(Available),
        (Faulted, ConnectorEvent::ClearFault) => Ok(Available),
        (current, ConnectorEvent::Fault) if current != Faulted => Ok(Faulted),
        _ => Err(InvalidTransition { status, event }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChargePointStatus::{Available, Faulted, Preparing};
    use ConnectorEvent::{ClearFault, Fault, Plug, Unplug};

    /// SN-03：列出 M1 三種狀態與四種事件的全部組合。
    #[test]
    fn transition_table_is_exhaustive() {
        let cases = [
            (Available, Plug, Some(Preparing)),
            (Available, Unplug, None),
            (Available, Fault, Some(Faulted)),
            (Available, ClearFault, None),
            (Preparing, Plug, None),
            (Preparing, Unplug, Some(Available)),
            (Preparing, Fault, Some(Faulted)),
            (Preparing, ClearFault, None),
            (Faulted, Plug, None),
            (Faulted, Unplug, None),
            (Faulted, Fault, None),
            (Faulted, ClearFault, Some(Available)),
        ];
        for (status, event, expected) in cases {
            assert_eq!(
                next_status(status, event).ok(),
                expected,
                "{status:?} + {event:?}"
            );
        }
    }
}
