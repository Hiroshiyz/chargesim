//! OCA schemas: StatusNotification.json / StatusNotificationResponse.json (2019-12).
use super::types::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusNotificationRequest {
    // Schema 僅規定 integer，未設定 minimum；此層不另加非負限制。
    pub connector_id: i64,
    pub error_code: ChargePointErrorCode,
    pub status: ChargePointStatus,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 50>"
    )]
    pub info: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<Timestamp>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 255>"
    )]
    pub vendor_id: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 50>"
    )]
    pub vendor_error_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusNotificationResponse {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChargePointStatus {
    Available,
    Preparing,
    Charging,
    #[serde(rename = "SuspendedEVSE")]
    SuspendedEvse,
    #[serde(rename = "SuspendedEV")]
    SuspendedEv,
    Finishing,
    Reserved,
    Unavailable,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChargePointErrorCode {
    ConnectorLockFailure,
    #[serde(rename = "EVCommunicationError")]
    EvCommunicationError,
    GroundFailure,
    HighTemperature,
    InternalError,
    LocalListConflict,
    NoError,
    OtherError,
    OverCurrentFailure,
    PowerMeterFailure,
    PowerSwitchFailure,
    ReaderFailure,
    ResetFailure,
    UnderVoltage,
    OverVoltage,
    WeakSignal,
}

impl<'de> Deserialize<'de> for StatusNotificationRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            // Schema 僅規定 integer，未設定 minimum；此層不另加非負限制。
            connector_id: i64,
            error_code: ChargePointErrorCode,
            status: ChargePointStatus,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 50>"
            )]
            info: Option<String>,
            #[serde(default, deserialize_with = "super::types::deserialize_present_option")]
            timestamp: Option<Timestamp>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 255>"
            )]
            vendor_id: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 50>"
            )]
            vendor_error_code: Option<String>,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            connector_id: fields.connector_id,
            error_code: fields.error_code,
            status: fields.status,
            info: fields.info,
            timestamp: fields.timestamp,
            vendor_id: fields.vendor_id,
            vendor_error_code: fields.vendor_error_code,
        })
    }
}

impl<'de> Deserialize<'de> for StatusNotificationResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {}
        let _: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn minimal() -> Value {
        json!({"connectorId":1,"errorCode":"NoError","status":"Available"})
    }

    #[test]
    fn minimal_request_roundtrips_without_optional_keys() -> Result<(), serde_json::Error> {
        let request: StatusNotificationRequest = serde_json::from_value(minimal())?;
        assert_eq!(request.connector_id, 1);
        assert_eq!(request.error_code, ChargePointErrorCode::NoError);
        assert_eq!(request.status, ChargePointStatus::Available);
        assert_eq!(request.info, None);
        assert_eq!(request.timestamp, None);
        assert_eq!(request.vendor_id, None);
        assert_eq!(request.vendor_error_code, None);
        assert_eq!(serde_json::to_value(request)?, minimal());
        Ok(())
    }

    #[test]
    fn full_request_roundtrips() -> Result<(), serde_json::Error> {
        let value = json!({
            "connectorId":0, "errorCode":"OtherError", "status":"Faulted", "info":"detail",
            "timestamp":"2026-12-02T10:00:00.123Z", "vendorId":"SIM", "vendorErrorCode":"E001"
        });
        let request: StatusNotificationRequest = serde_json::from_value(value.clone())?;
        assert_eq!(request.info.as_deref(), Some("detail"));
        assert_eq!(request.vendor_id.as_deref(), Some("SIM"));
        assert_eq!(request.vendor_error_code.as_deref(), Some("E001"));
        assert!(request.timestamp.is_some());
        assert_eq!(serde_json::to_value(request)?, value);
        Ok(())
    }

    #[test]
    fn request_requires_each_required_field() {
        for field in ["connectorId", "errorCode", "status"] {
            let mut value = minimal();
            if let Some(object) = value.as_object_mut() {
                object.remove(field);
            }
            assert!(
                serde_json::from_value::<StatusNotificationRequest>(value).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn connector_id_requires_an_integer() -> Result<(), serde_json::Error> {
        for invalid in [json!("1"), json!(1.5), json!(true), json!(null)] {
            let mut value = minimal();
            value["connectorId"] = invalid;
            assert!(serde_json::from_value::<StatusNotificationRequest>(value).is_err());
        }
        // 官方 Schema 未指定 minimum；不在 JSON Models 額外加入業務規則。
        for id in [0, 1, -1, i64::MAX] {
            let mut value = minimal();
            value["connectorId"] = json!(id);
            let request: StatusNotificationRequest = serde_json::from_value(value)?;
            assert_eq!(request.connector_id, id);
        }
        Ok(())
    }

    #[test]
    fn all_statuses_roundtrip_with_exact_spellings() -> Result<(), serde_json::Error> {
        for (name, expected) in [
            ("Available", ChargePointStatus::Available),
            ("Preparing", ChargePointStatus::Preparing),
            ("Charging", ChargePointStatus::Charging),
            ("SuspendedEVSE", ChargePointStatus::SuspendedEvse),
            ("SuspendedEV", ChargePointStatus::SuspendedEv),
            ("Finishing", ChargePointStatus::Finishing),
            ("Reserved", ChargePointStatus::Reserved),
            ("Unavailable", ChargePointStatus::Unavailable),
            ("Faulted", ChargePointStatus::Faulted),
        ] {
            let mut value = minimal();
            value["status"] = json!(name);
            let request: StatusNotificationRequest = serde_json::from_value(value.clone())?;
            assert_eq!(request.status, expected);
            assert_eq!(serde_json::to_value(request)?, value);
        }
        Ok(())
    }

    #[test]
    fn all_error_codes_roundtrip_with_exact_spellings() -> Result<(), serde_json::Error> {
        for (name, expected) in [
            (
                "ConnectorLockFailure",
                ChargePointErrorCode::ConnectorLockFailure,
            ),
            (
                "EVCommunicationError",
                ChargePointErrorCode::EvCommunicationError,
            ),
            ("GroundFailure", ChargePointErrorCode::GroundFailure),
            ("HighTemperature", ChargePointErrorCode::HighTemperature),
            ("InternalError", ChargePointErrorCode::InternalError),
            ("LocalListConflict", ChargePointErrorCode::LocalListConflict),
            ("NoError", ChargePointErrorCode::NoError),
            ("OtherError", ChargePointErrorCode::OtherError),
            (
                "OverCurrentFailure",
                ChargePointErrorCode::OverCurrentFailure,
            ),
            ("PowerMeterFailure", ChargePointErrorCode::PowerMeterFailure),
            (
                "PowerSwitchFailure",
                ChargePointErrorCode::PowerSwitchFailure,
            ),
            ("ReaderFailure", ChargePointErrorCode::ReaderFailure),
            ("ResetFailure", ChargePointErrorCode::ResetFailure),
            ("UnderVoltage", ChargePointErrorCode::UnderVoltage),
            ("OverVoltage", ChargePointErrorCode::OverVoltage),
            ("WeakSignal", ChargePointErrorCode::WeakSignal),
        ] {
            let mut value = minimal();
            value["errorCode"] = json!(name);
            let request: StatusNotificationRequest = serde_json::from_value(value.clone())?;
            assert_eq!(request.error_code, expected);
            assert_eq!(serde_json::to_value(request)?, value);
        }
        Ok(())
    }

    #[test]
    fn rejects_invalid_enum_values() {
        for (field, invalid) in [
            ("status", json!("available")),
            ("status", json!("SuspendedEv")),
            ("status", json!(null)),
            ("status", json!(1)),
            ("errorCode", json!("Unknown")),
            ("errorCode", json!("EvCommunicationError")),
            ("errorCode", json!(null)),
            ("errorCode", json!(1)),
        ] {
            let mut value = minimal();
            value[field] = invalid;
            assert!(serde_json::from_value::<StatusNotificationRequest>(value).is_err());
        }
    }

    #[test]
    fn optional_strings_enforce_character_limits_on_input_and_output()
    -> Result<(), serde_json::Error> {
        for (field, max) in [("info", 50), ("vendorId", 255), ("vendorErrorCode", 50)] {
            for text in [String::new(), "充".repeat(max)] {
                let mut value = minimal();
                value[field] = json!(text);
                let request: StatusNotificationRequest = serde_json::from_value(value.clone())?;
                assert_eq!(serde_json::to_value(request)?, value);
            }
            let mut value = minimal();
            value[field] = json!("充".repeat(max + 1));
            assert!(serde_json::from_value::<StatusNotificationRequest>(value).is_err());
            let mut request: StatusNotificationRequest = serde_json::from_value(minimal())?;
            let too_long = Some("A".repeat(max + 1));
            match field {
                "info" => request.info = too_long,
                "vendorId" => request.vendor_id = too_long,
                _ => request.vendor_error_code = too_long,
            }
            assert!(serde_json::to_value(request).is_err());
        }
        Ok(())
    }

    #[test]
    fn optional_fields_reject_null_and_wrong_types() {
        for field in ["info", "timestamp", "vendorId", "vendorErrorCode"] {
            for invalid in [json!(null), json!(123), json!(true)] {
                let mut value = minimal();
                value[field] = invalid;
                assert!(
                    serde_json::from_value::<StatusNotificationRequest>(value).is_err(),
                    "{field}"
                );
            }
        }
        for invalid in ["2026-02-29T10:00:00Z", "2026-12-02T10:00:00", "invalid"] {
            let mut value = minimal();
            value["timestamp"] = json!(invalid);
            assert!(serde_json::from_value::<StatusNotificationRequest>(value).is_err());
        }
    }

    #[test]
    fn rejects_unknown_fields_and_non_object_requests() {
        let mut extra = minimal();
        extra["extra"] = json!(1);
        for value in [extra, json!(null), json!([1, "NoError", "Available"])] {
            assert!(serde_json::from_value::<StatusNotificationRequest>(value).is_err());
        }
    }

    #[test]
    fn response_is_an_empty_object() -> Result<(), serde_json::Error> {
        let response: StatusNotificationResponse = serde_json::from_str("{}")?;
        assert_eq!(serde_json::to_value(response)?, json!({}));
        for value in [json!([]), json!(null), json!({"extra":1})] {
            assert!(serde_json::from_value::<StatusNotificationResponse>(value).is_err());
        }
        Ok(())
    }
}
