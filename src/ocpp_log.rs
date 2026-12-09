//! 最近的 OCPP 訊息紀錄，供控制台除錯。只保留固定筆數，並遮罩敏感欄位。
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::ocpp::message::{OcppMessage, parse_ocpp_message};

/// 全服務保留的筆數；超過時丟棄最舊的。
const CAPACITY: usize = 1000;
const MASK: &str = "***";

/// 從模擬器的角度看，訊息是送出或收到。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Direction {
    Tx,
    Rx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Kind {
    Call,
    CallResult,
    CallError,
    /// 無法解析的訊框；不保留原文，避免留下未遮罩的內容。
    Invalid,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub sequence: u64,
    pub time: String,
    pub charger_id: String,
    pub site_id: String,
    pub direction: Direction,
    pub kind: Kind,
    /// 回覆本身不帶 action，由對應的 CALL 找出；找不到時為 `None`。
    pub action: Option<String>,
    pub message_id: String,
    /// 回覆距離對應 CALL 的毫秒數。
    pub elapsed_ms: Option<i64>,
    pub payload: Value,
    #[serde(skip)]
    at: DateTime<Utc>,
}

/// 各樁共用的紀錄。這不是樁的狀態，鎖只在寫入或複製時短暫持有。
#[derive(Debug, Default)]
pub struct OcppLog {
    entries: Mutex<VecDeque<Entry>>,
}

impl OcppLog {
    /// 記錄一筆收到或送出的訊框。
    pub fn record(&self, charger_id: &str, direction: Direction, text: &str, at: DateTime<Utc>) {
        self.record_for(("", charger_id), direction, text, at);
    }

    /// 記錄來源站與樁，設備移除後仍可依來源查詢。
    pub fn record_for(
        &self,
        source: (&str, &str),
        direction: Direction,
        text: &str,
        at: DateTime<Utc>,
    ) {
        let (site_id, charger_id) = source;
        let (kind, action, message_id, mut payload) = describe(text);
        mask(&mut payload);
        let mut entries = self.lock();
        let call = match kind {
            Kind::CallResult | Kind::CallError => entries.iter().rev().find(|entry| {
                entry.kind == Kind::Call
                    && entry.direction != direction
                    && entry.message_id == message_id
                    && entry.charger_id == charger_id
            }),
            Kind::Call | Kind::Invalid => None,
        };
        let entry = Entry {
            sequence: entries.back().map_or(1, |entry| entry.sequence + 1),
            time: at.to_rfc3339_opts(SecondsFormat::Millis, true),
            charger_id: charger_id.to_owned(),
            site_id: site_id.to_owned(),
            direction,
            kind,
            action: action.or_else(|| call.and_then(|call| call.action.clone())),
            elapsed_ms: call.map(|call| (at - call.at).num_milliseconds()),
            message_id,
            payload,
            at,
        };
        if entries.len() == CAPACITY {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    /// 由新到舊列出紀錄；`charger_id` 為 `None` 時包含所有樁。
    pub fn recent(&self, charger_id: Option<&str>, limit: usize) -> Vec<Entry> {
        self.filtered(None, charger_id, limit)
    }

    /// 場站與樁條件取交集，再套用筆數上限。
    pub fn filtered(
        &self,
        site_id: Option<&str>,
        charger_id: Option<&str>,
        limit: usize,
    ) -> Vec<Entry> {
        self.lock()
            .iter()
            .rev()
            .filter(|entry| site_id.is_none_or(|id| entry.site_id == id))
            .filter(|entry| charger_id.is_none_or(|id| entry.charger_id == id))
            .take(limit)
            .cloned()
            .collect()
    }

    /// 持有鎖的程式 panic 時最多少一筆紀錄，內容仍可使用，因此忽略 poison。
    fn lock(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn describe(text: &str) -> (Kind, Option<String>, String, Value) {
    match parse_ocpp_message(text) {
        Ok(OcppMessage::Call {
            message_id,
            action,
            payload,
        }) => (Kind::Call, Some(action), message_id, payload.into()),
        Ok(OcppMessage::CallResult {
            message_id,
            payload,
        }) => (Kind::CallResult, None, message_id, payload.into()),
        Ok(OcppMessage::CallError {
            message_id,
            error_code,
            error_description,
            error_details,
        }) => {
            let payload = json!({
                "errorCode": error_code,
                "errorDescription": error_description,
                "errorDetails": error_details,
            });
            (Kind::CallError, None, message_id, payload)
        }
        Err(error) => {
            let payload = json!({"error": error.to_string(), "bytes": text.len()});
            (Kind::Invalid, None, String::new(), payload)
        }
    }
}

/// 遮罩卡號與認證金鑰，包含巢狀欄位。
fn mask(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(mask),
        Value::Object(fields) => {
            let secret_setting = is_authorization_key(fields);
            for (name, field) in fields {
                match name.as_str() {
                    "idTag" | "parentIdTag" => *field = MASK.into(),
                    "value" if secret_setting => *field = MASK.into(),
                    _ => mask(field),
                }
            }
        }
        _ => {}
    }
}

/// ChangeConfiguration 與 GetConfiguration 以 `key`／`value` 傳遞設定。
fn is_authorization_key(fields: &Map<String, Value>) -> bool {
    fields
        .get("key")
        .and_then(Value::as_str)
        .is_some_and(|key| key.eq_ignore_ascii_case("AuthorizationKey"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeDelta;

    #[test]
    fn replies_are_linked_to_the_call_of_the_same_charger() {
        let (log, start) = (OcppLog::default(), Utc::now());
        log.record("A", Direction::Tx, r#"[2,"1","Heartbeat",{}]"#, start);
        log.record("B", Direction::Tx, r#"[2,"1","Authorize",{}]"#, start);
        let later = start + TimeDelta::milliseconds(25);
        log.record("A", Direction::Rx, r#"[3,"1",{}]"#, later);

        let entries = log.recent(Some("A"), 10);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kind, Kind::CallResult);
        assert_eq!(entries[0].action.as_deref(), Some("Heartbeat"));
        assert_eq!(entries[0].elapsed_ms, Some(25));
    }

    #[test]
    fn secrets_are_masked_and_invalid_frames_are_not_kept() -> Result<(), serde_json::Error> {
        let log = OcppLog::default();
        for text in [
            r#"[2,"1","Authorize",{"idTag":"CARD-1"}]"#,
            r#"[3,"1",{"idTagInfo":{"status":"Accepted","parentIdTag":"CARD-1"}}]"#,
            r#"[2,"2","ChangeConfiguration",{"key":"AuthorizationKey","value":"CARD-1"}]"#,
            r#"[3,"3",{"configurationKey":[{"key":"authorizationkey","value":"CARD-1"}]}]"#,
            r#"["CARD-1""#,
        ] {
            log.record("A", Direction::Rx, text, Utc::now());
        }
        let text = serde_json::to_string(&log.recent(None, 10))?;
        assert!(!text.contains("CARD-1"), "{text}");
        assert!(text.contains("Accepted"));
        Ok(())
    }

    #[test]
    fn oldest_entries_are_dropped() {
        let log = OcppLog::default();
        for _ in 0..CAPACITY + 5 {
            log.record("A", Direction::Tx, "x", Utc::now());
        }
        let entries = log.recent(None, usize::MAX);
        assert_eq!(entries.len(), CAPACITY);
        assert_eq!(entries[0].sequence, 1005);
    }
}
