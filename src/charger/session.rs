//! 單支樁的註冊、CALL 排程與槍口狀態。
//!
//! 這一層不做 IO：呼叫端餵入事件與目前時間，再用 [`Session::poll_send`] 取出要送的訊框。
//! 同一時間最多只有一筆自己發起的 CALL 在等待回覆。
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value};

use super::connector::{ConnectorEvent, InvalidTransition, next_status};
use super::wire::{self, decode};
use crate::clock::{Now, ProtocolClock};
use crate::ocpp::boot_notification::{BootNotificationResponse, RegistrationStatus};
use crate::ocpp::heartbeat::HeartbeatResponse;
use crate::ocpp::message::{OcppMessage, parse_ocpp_message};
use crate::ocpp::status_notification::{ChargePointStatus, StatusNotificationResponse};

/// PRD §3.2：每筆 CALL 的回覆期限。
pub const CALL_TIMEOUT: Duration = Duration::from_secs(30);
/// PRD §3.2：Boot 失敗且 CSMS 沒有給有效等待時間時的重試間隔。
pub const BOOT_RETRY: Duration = Duration::from_secs(60);

/// 啟動一支樁所需的固定資料。
#[derive(Debug, Clone)]
pub struct Profile {
    pub vendor: String,
    pub model: String,
    /// 實體槍數，不含代表整樁的 connector 0。
    pub connectors: usize,
    /// CSMS 接受註冊卻沒有給正數 interval 時使用。
    pub default_heartbeat: Duration,
}

/// 樁在 CSMS 的註冊進度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Registration {
    Unregistered,
    Pending,
    Rejected,
    Accepted,
}

/// 槍口命令無法執行的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    #[error("沒有編號 {0} 的槍")]
    UnknownConnector(usize),
    #[error(transparent)]
    InvalidTransition(#[from] InvalidTransition),
}

#[derive(Debug, Clone, Copy)]
enum Request {
    Boot,
    Heartbeat,
    Status(usize),
}

#[derive(Debug)]
struct PendingCall {
    id: String,
    request: Request,
    deadline: Instant,
}

#[derive(Debug)]
struct Connector {
    status: ChargePointStatus,
    changed_at: DateTime<Utc>,
    /// 最後一次送給 CSMS 的狀態；`None` 代表需要重新通知。
    reported: Option<ChargePointStatus>,
}

/// 單支樁的完整狀態，只由該樁的狀態 Task 擁有。
#[derive(Debug)]
pub struct Session {
    profile: Profile,
    registration: Registration,
    /// 目前有效的連線世代；`None` 代表離線。
    connection: Option<u64>,
    pending: Option<PendingCall>,
    boot_due: Instant,
    heartbeat_due: Instant,
    heartbeat_interval: Duration,
    /// 索引就是 connectorId，0 代表整樁。
    connectors: Vec<Connector>,
    clock: ProtocolClock,
    last_id: u64,
}

impl Session {
    /// 建立剛啟動、尚未連線的樁；連上線後會立刻送 BootNotification。
    pub fn new(profile: Profile, now: Now) -> Self {
        let connectors = (0..=profile.connectors)
            .map(|_| Connector {
                status: ChargePointStatus::Available,
                changed_at: now.utc,
                reported: None,
            })
            .collect();
        Self {
            heartbeat_interval: profile.default_heartbeat,
            profile,
            registration: Registration::Unregistered,
            connection: None,
            pending: None,
            boot_due: now.mono,
            heartbeat_due: now.mono,
            connectors,
            clock: ProtocolClock::default(),
            last_id: 0,
        }
    }

    /// 目前使用的 Heartbeat 間隔。
    pub fn heartbeat_interval(&self) -> Duration {
        self.heartbeat_interval
    }

    pub fn registration(&self) -> Registration {
        self.registration
    }

    pub fn connection(&self) -> Option<u64> {
        self.connection
    }

    /// 依 connectorId 順序列出狀態，第一個是代表整樁的 connector 0。
    pub fn statuses(&self) -> impl Iterator<Item = ChargePointStatus> + '_ {
        self.connectors.iter().map(|connector| connector.status)
    }

    pub fn on_connected(&mut self, connection: u64, now: Now) {
        self.connection = None;
        self.fail_pending("連線已更換", now);
        self.connection = Some(connection);
    }

    /// 只處理目前世代的斷線；舊連線的事件直接忽略。
    pub fn on_disconnected(&mut self, connection: u64, now: Now) {
        if self.connection == Some(connection) {
            self.connection = None;
            self.fail_pending("連線中斷", now);
        }
    }

    /// 清理逾時的 CALL。
    pub fn on_tick(&mut self, now: Now) {
        if self
            .pending
            .as_ref()
            .is_some_and(|call| call.deadline <= now.mono)
        {
            self.fail_pending("等待回覆逾時", now);
        }
    }

    /// 下一次需要喚醒的時間；`None` 代表只需等待外部事件。
    pub fn next_deadline(&self) -> Option<Instant> {
        self.connection?;
        Some(match (&self.pending, self.registration) {
            (Some(call), _) => call.deadline,
            (None, Registration::Accepted) => self.heartbeat_due,
            (None, _) => self.boot_due,
        })
    }

    /// 對單一槍口套用事件；整樁故障期間不能單獨排除某支槍。
    ///
    /// # Errors
    /// 槍號不存在，或目前狀態不允許該事件。
    pub fn apply(
        &mut self,
        id: usize,
        event: ConnectorEvent,
        now: Now,
    ) -> Result<(), CommandError> {
        let charger_status = self.connectors[0].status;
        let connector = match self.connectors.get_mut(id) {
            Some(connector) if id > 0 => connector,
            _ => return Err(CommandError::UnknownConnector(id)),
        };
        if charger_status == ChargePointStatus::Faulted {
            let status = charger_status;
            return Err(InvalidTransition { status, event }.into());
        }
        connector.status = next_status(connector.status, event)?;
        connector.changed_at = now.utc;
        Ok(())
    }

    /// 對整支樁套用故障或故障排除。以 connector 0 判斷是否允許，所有槍口跟著變成相同狀態。
    ///
    /// # Errors
    /// 目前狀態不允許該事件。
    pub fn apply_all(&mut self, event: ConnectorEvent, now: Now) -> Result<(), CommandError> {
        let next = next_status(self.connectors[0].status, event)?;
        for connector in &mut self.connectors {
            connector.status = next;
            connector.changed_at = now.utc;
        }
        Ok(())
    }

    /// 取出現在可以送的 CALL；離線、已有 CALL 等待中或沒有到期工作時回傳 `None`。
    pub fn poll_send(&mut self, now: Now) -> Option<String> {
        self.connection?;
        if self.pending.is_some() {
            return None;
        }
        let request = self.next_request(now.mono)?;
        self.last_id += 1;
        let id = self.last_id.to_string();
        self.pending = Some(PendingCall {
            id: id.clone(),
            request,
            deadline: now.mono + CALL_TIMEOUT,
        });
        let encoded = self.encode(id, request);
        self.mark_sent(request, now.mono);
        encoded
            .inspect_err(|error| {
                tracing::error!(%error, ?request, "無法產生 OCPP 請求");
                self.fail_pending("請求內容不合法", now);
            })
            .ok()
    }

    /// 處理入站訊框；需要回覆 CSMS 的 CALL 時回傳回覆訊框。
    pub fn on_text(&mut self, connection: u64, text: &str, now: Now) -> Option<String> {
        if self.connection != Some(connection) {
            return None;
        }
        match parse_ocpp_message(text) {
            Ok(OcppMessage::Call {
                message_id, action, ..
            }) => self.answer_call(message_id, &action),
            Ok(OcppMessage::CallResult {
                message_id,
                payload,
            }) => {
                let call = self.take_pending(&message_id)?;
                self.on_result(call.request, payload, now);
                None
            }
            Ok(OcppMessage::CallError {
                message_id,
                error_code,
                ..
            }) => {
                let call = self.take_pending(&message_id)?;
                self.on_failure(call.request, &format!("CALLERROR {error_code}"), now);
                None
            }
            Err(error) => {
                tracing::warn!(%error, "忽略無法解析的訊框");
                None
            }
        }
    }

    fn next_request(&self, now: Instant) -> Option<Request> {
        if self.registration != Registration::Accepted {
            return (self.boot_due <= now).then_some(Request::Boot);
        }
        let changed = |connector: &Connector| connector.reported != Some(connector.status);
        match self.connectors.iter().position(changed) {
            Some(id) => Some(Request::Status(id)),
            None => (self.heartbeat_due <= now).then_some(Request::Heartbeat),
        }
    }

    fn mark_sent(&mut self, request: Request, now: Instant) {
        match request {
            Request::Boot => {}
            Request::Heartbeat => self.heartbeat_due = now + self.heartbeat_interval,
            Request::Status(id) => {
                let connector = &mut self.connectors[id];
                connector.reported = Some(connector.status);
            }
        }
    }

    fn encode(&self, id: String, request: Request) -> Result<String, serde_json::Error> {
        match request {
            Request::Boot => wire::boot(id, &self.profile),
            Request::Heartbeat => wire::heartbeat(id),
            Request::Status(number) => {
                let connector = &self.connectors[number];
                let timestamp = self.clock.timestamp(connector.changed_at);
                wire::status(id, number, connector.status, timestamp)
            }
        }
    }

    /// M1 尚未支援任何 CSMS 指令，一律回 NotImplemented；Rejected 期間不得回覆。
    fn answer_call(&self, message_id: String, action: &str) -> Option<String> {
        if self.registration == Registration::Rejected {
            tracing::info!(action, "註冊被拒絕期間不回覆 CSMS 請求");
            return None;
        }
        tracing::info!(action, "尚未支援的 CSMS 請求");
        wire::not_implemented(message_id)
    }

    fn take_pending(&mut self, message_id: &str) -> Option<PendingCall> {
        let call = self.pending.take_if(|call| call.id == message_id);
        if call.is_none() {
            tracing::warn!(message_id, "忽略無法配對的回覆");
        }
        call
    }

    fn on_result(&mut self, request: Request, payload: Map<String, Value>, now: Now) {
        let result = match request {
            Request::Boot => decode(payload).map(|response| self.on_boot(&response, now)),
            Request::Heartbeat => decode(payload).map(|response: HeartbeatResponse| {
                self.clock.sync(&response.current_time, now.utc);
            }),
            Request::Status(_) => decode(payload).map(|_: StatusNotificationResponse| ()),
        };
        if let Err(error) = result {
            self.on_failure(request, &format!("回覆內容不合法：{error}"), now);
        }
    }

    fn on_boot(&mut self, response: &BootNotificationResponse, now: Now) {
        let interval = positive_seconds(response.interval);
        self.clock.sync(&response.current_time, now.utc);
        self.registration = match response.status {
            RegistrationStatus::Accepted => {
                self.heartbeat_interval = interval.unwrap_or(self.profile.default_heartbeat);
                self.heartbeat_due = now.mono + self.heartbeat_interval;
                Registration::Accepted
            }
            RegistrationStatus::Pending => Registration::Pending,
            RegistrationStatus::Rejected => Registration::Rejected,
        };
        self.boot_due = now.mono + interval.unwrap_or(BOOT_RETRY);
        tracing::info!(status = ?response.status, interval = response.interval, "BootNotification 回覆");
    }

    /// 斷線時未確認的狀態通知要在重連後補送，其他失敗不重送。
    fn fail_pending(&mut self, reason: &str, now: Now) {
        let Some(call) = self.pending.take() else {
            return;
        };
        if let (Request::Status(id), None) = (call.request, self.connection) {
            self.connectors[id].reported = None;
        }
        self.on_failure(call.request, reason, now);
    }

    fn on_failure(&mut self, request: Request, reason: &str, now: Now) {
        tracing::warn!(?request, reason, "OCPP 請求失敗");
        if matches!(request, Request::Boot) {
            self.boot_due = now.mono + BOOT_RETRY;
        }
    }
}

/// 0 與負數視為沒有提供；上限取 `u32::MAX` 秒，避免計算期限時溢位。
fn positive_seconds(seconds: i64) -> Option<Duration> {
    (seconds > 0).then(|| Duration::from_secs(seconds.unsigned_abs().min(u32::MAX.into())))
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
