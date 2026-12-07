//! 把樁的狀態組成 OCPP 訊框；不保存狀態，也不決定何時送出。
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::session::Profile;
use crate::ocpp::boot_notification::BootNotificationRequest;
use crate::ocpp::heartbeat::HeartbeatRequest;
use crate::ocpp::message::OcppMessage;
use crate::ocpp::status_notification::{
    ChargePointErrorCode, ChargePointStatus, StatusNotificationRequest,
};
use crate::ocpp::types::Timestamp;

pub(super) fn boot(id: String, profile: &Profile) -> Result<String, serde_json::Error> {
    let request = BootNotificationRequest {
        charge_point_vendor: profile.vendor.clone(),
        charge_point_model: profile.model.clone(),
        charge_point_serial_number: None,
        charge_box_serial_number: None,
        firmware_version: None,
        iccid: None,
        imsi: None,
        meter_type: None,
        meter_serial_number: None,
    };
    encode_call(id, "BootNotification", &request)
}

pub(super) fn heartbeat(id: String) -> Result<String, serde_json::Error> {
    encode_call(id, "Heartbeat", &HeartbeatRequest {})
}

pub(super) fn status(
    id: String,
    connector: usize,
    status: ChargePointStatus,
    timestamp: Option<Timestamp>,
) -> Result<String, serde_json::Error> {
    let error_code = match status {
        ChargePointStatus::Faulted => ChargePointErrorCode::OtherError,
        _ => ChargePointErrorCode::NoError,
    };
    let request = StatusNotificationRequest {
        connector_id: connector as i64,
        error_code,
        status,
        info: None,
        timestamp,
        vendor_id: None,
        vendor_error_code: None,
    };
    encode_call(id, "StatusNotification", &request)
}

/// 未支援 action 的 CALLERROR 回覆。
pub(super) fn not_implemented(message_id: String) -> Option<String> {
    let reply = OcppMessage::CallError {
        message_id,
        error_code: "NotImplemented".to_owned(),
        error_description: String::new(),
        error_details: Map::new(),
    };
    serde_json::to_string(&reply)
        .inspect_err(|error| tracing::error!(%error, "無法產生 CALLERROR"))
        .ok()
}

fn encode_call<T: Serialize>(
    message_id: String,
    action: &str,
    payload: &T,
) -> Result<String, serde_json::Error> {
    serde_json::to_string(&OcppMessage::Call {
        message_id,
        action: action.to_owned(),
        payload: serde_json::from_value(serde_json::to_value(payload)?)?,
    })
}

/// 把 CALLRESULT 的 payload 轉成指定的回覆型別。
pub(super) fn decode<T: DeserializeOwned>(
    payload: Map<String, Value>,
) -> Result<T, serde_json::Error> {
    serde_json::from_value(Value::Object(payload))
}
