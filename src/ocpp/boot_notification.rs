//! OCA schemas: BootNotification.json / BootNotificationResponse.json (2019-12).
use serde::{Deserialize, Serialize};

use super::types::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootNotificationRequest {
    #[serde(serialize_with = "super::types::serialize_string::<_, 20>")]
    pub charge_point_vendor: String,
    #[serde(serialize_with = "super::types::serialize_string::<_, 20>")]
    pub charge_point_model: String,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 25>"
    )]
    pub charge_point_serial_number: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 25>"
    )]
    pub charge_box_serial_number: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 50>"
    )]
    pub firmware_version: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 20>"
    )]
    pub iccid: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 20>"
    )]
    pub imsi: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 25>"
    )]
    pub meter_type: Option<String>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 25>"
    )]
    pub meter_serial_number: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationStatus {
    Accepted,
    Pending,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootNotificationResponse {
    pub status: RegistrationStatus,
    pub current_time: Timestamp,
    // JSON Schema 僅指定 integer；排程使用時再驗證適用範圍。
    pub interval: i64,
}

impl<'de> Deserialize<'de> for BootNotificationRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            #[serde(deserialize_with = "super::types::deserialize_string::<_, 20>")]
            charge_point_vendor: String,
            #[serde(deserialize_with = "super::types::deserialize_string::<_, 20>")]
            charge_point_model: String,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 25>"
            )]
            charge_point_serial_number: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 25>"
            )]
            charge_box_serial_number: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 50>"
            )]
            firmware_version: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 20>"
            )]
            iccid: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 20>"
            )]
            imsi: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 25>"
            )]
            meter_type: Option<String>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 25>"
            )]
            meter_serial_number: Option<String>,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            charge_point_vendor: fields.charge_point_vendor,
            charge_point_model: fields.charge_point_model,
            charge_point_serial_number: fields.charge_point_serial_number,
            charge_box_serial_number: fields.charge_box_serial_number,
            firmware_version: fields.firmware_version,
            iccid: fields.iccid,
            imsi: fields.imsi,
            meter_type: fields.meter_type,
            meter_serial_number: fields.meter_serial_number,
        })
    }
}

impl<'de> Deserialize<'de> for BootNotificationResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            status: RegistrationStatus,
            current_time: Timestamp,
            interval: i64,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            status: fields.status,
            current_time: fields.current_time,
            interval: fields.interval,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const OPTIONAL_FIELDS: [(&str, usize); 7] = [
        ("chargePointSerialNumber", 25),
        ("chargeBoxSerialNumber", 25),
        ("firmwareVersion", 50),
        ("iccid", 20),
        ("imsi", 20),
        ("meterType", 25),
        ("meterSerialNumber", 25),
    ];

    fn minimal_request() -> Value {
        json!({"chargePointVendor":"SIM","chargePointModel":"Model-A"})
    }

    fn valid_response() -> Value {
        json!({"status":"Accepted","currentTime":"2026-12-02T10:00:00Z","interval":300})
    }

    #[test]
    fn minimal_request_roundtrips_and_omits_optional_fields() -> Result<(), serde_json::Error> {
        let request: BootNotificationRequest = serde_json::from_value(minimal_request())?;
        assert_eq!(request.charge_point_vendor, "SIM");
        assert_eq!(request.charge_point_model, "Model-A");
        assert_eq!(request.charge_point_serial_number, None);
        assert_eq!(request.charge_box_serial_number, None);
        assert_eq!(request.firmware_version, None);
        assert_eq!(request.iccid, None);
        assert_eq!(request.imsi, None);
        assert_eq!(request.meter_type, None);
        assert_eq!(request.meter_serial_number, None);
        assert_eq!(serde_json::to_value(request)?, minimal_request());
        Ok(())
    }

    #[test]
    fn full_request_roundtrips_with_exact_field_names() -> Result<(), serde_json::Error> {
        let value = json!({
            "chargePointVendor":"SIM", "chargePointModel":"Model-A",
            "chargePointSerialNumber":"CP001", "chargeBoxSerialNumber":"BOX001",
            "firmwareVersion":"1.0.0", "iccid":"89010000000000000001",
            "imsi":"466010000000001", "meterType":"AC", "meterSerialNumber":"M001"
        });
        let request: BootNotificationRequest = serde_json::from_value(value.clone())?;
        assert_eq!(request.charge_point_serial_number.as_deref(), Some("CP001"));
        assert_eq!(request.charge_box_serial_number.as_deref(), Some("BOX001"));
        assert_eq!(request.firmware_version.as_deref(), Some("1.0.0"));
        assert_eq!(request.iccid.as_deref(), Some("89010000000000000001"));
        assert_eq!(request.imsi.as_deref(), Some("466010000000001"));
        assert_eq!(request.meter_type.as_deref(), Some("AC"));
        assert_eq!(request.meter_serial_number.as_deref(), Some("M001"));
        assert_eq!(serde_json::to_value(request)?, value);
        Ok(())
    }

    #[test]
    fn request_requires_vendor_and_model() {
        for field in ["chargePointVendor", "chargePointModel"] {
            let mut value = minimal_request();
            if let Some(object) = value.as_object_mut() {
                object.remove(field);
            }
            assert!(
                serde_json::from_value::<BootNotificationRequest>(value).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn required_strings_reject_null_and_wrong_types() {
        for field in ["chargePointVendor", "chargePointModel"] {
            for invalid in [json!(null), json!(123), json!(true), json!([])] {
                let mut value = minimal_request();
                value[field] = invalid;
                assert!(
                    serde_json::from_value::<BootNotificationRequest>(value).is_err(),
                    "{field}"
                );
            }
        }
    }

    #[test]
    fn required_string_lengths_count_unicode_characters() -> Result<(), serde_json::Error> {
        for field in ["chargePointVendor", "chargePointModel"] {
            for text in [String::new(), "A".repeat(20), "充".repeat(20)] {
                let mut value = minimal_request();
                value[field] = json!(text);
                let request: BootNotificationRequest = serde_json::from_value(value.clone())?;
                assert_eq!(serde_json::to_value(request)?, value);
            }
            let mut value = minimal_request();
            value[field] = json!("充".repeat(21));
            assert!(serde_json::from_value::<BootNotificationRequest>(value).is_err());
        }
        Ok(())
    }

    #[test]
    fn optional_string_lengths_and_independent_presence_match_schema()
    -> Result<(), serde_json::Error> {
        for (field, max) in OPTIONAL_FIELDS {
            for text in [String::new(), "A".repeat(max), "充".repeat(max)] {
                let mut value = minimal_request();
                value[field] = json!(text);
                let request: BootNotificationRequest = serde_json::from_value(value.clone())?;
                assert_eq!(serde_json::to_value(request)?, value);
            }
            let mut value = minimal_request();
            value[field] = json!("充".repeat(max + 1));
            assert!(
                serde_json::from_value::<BootNotificationRequest>(value).is_err(),
                "{field}"
            );
        }
        Ok(())
    }

    #[test]
    fn optional_strings_reject_null_and_wrong_types() {
        for (field, _) in OPTIONAL_FIELDS {
            for invalid in [json!(null), json!(123), json!(true), json!({})] {
                let mut value = minimal_request();
                value[field] = invalid;
                assert!(
                    serde_json::from_value::<BootNotificationRequest>(value).is_err(),
                    "{field}"
                );
            }
        }
    }

    #[test]
    fn serialization_rejects_oversized_strings() -> Result<(), serde_json::Error> {
        let mut fields = vec![("chargePointVendor", 20), ("chargePointModel", 20)];
        fields.extend(OPTIONAL_FIELDS);
        for (field, max) in fields {
            let mut request: BootNotificationRequest = serde_json::from_value(minimal_request())?;
            let oversized = "充".repeat(max + 1);
            // 直接修改 Rust Model，確認輸出端同樣執行長度檢查。
            match field {
                "chargePointVendor" => request.charge_point_vendor = oversized,
                "chargePointModel" => request.charge_point_model = oversized,
                "chargePointSerialNumber" => request.charge_point_serial_number = Some(oversized),
                "chargeBoxSerialNumber" => request.charge_box_serial_number = Some(oversized),
                "firmwareVersion" => request.firmware_version = Some(oversized),
                "iccid" => request.iccid = Some(oversized),
                "imsi" => request.imsi = Some(oversized),
                "meterType" => request.meter_type = Some(oversized),
                "meterSerialNumber" => request.meter_serial_number = Some(oversized),
                _ => panic!("測試欄位表包含未知欄位"),
            }
            assert!(serde_json::to_value(request).is_err(), "{field}");
        }
        Ok(())
    }

    #[test]
    fn request_rejects_unknown_fields_and_non_objects() {
        let mut extra = minimal_request();
        extra["extra"] = json!(1);
        for value in [extra, json!(null), json!(["SIM", "Model-A"])] {
            assert!(serde_json::from_value::<BootNotificationRequest>(value).is_err());
        }
    }

    #[test]
    fn all_registration_statuses_roundtrip() -> Result<(), serde_json::Error> {
        for (name, expected) in [
            ("Accepted", RegistrationStatus::Accepted),
            ("Pending", RegistrationStatus::Pending),
            ("Rejected", RegistrationStatus::Rejected),
        ] {
            let mut value = valid_response();
            value["status"] = json!(name);
            let response: BootNotificationResponse = serde_json::from_value(value.clone())?;
            assert_eq!(response.status, expected);
            assert_eq!(response.current_time.as_str(), "2026-12-02T10:00:00Z");
            assert_eq!(response.interval, 300);
            assert_eq!(serde_json::to_value(response)?, value);
        }
        Ok(())
    }

    #[test]
    fn response_requires_every_field() {
        for field in ["status", "currentTime", "interval"] {
            let mut value = valid_response();
            if let Some(object) = value.as_object_mut() {
                object.remove(field);
            }
            assert!(
                serde_json::from_value::<BootNotificationResponse>(value).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn response_rejects_invalid_enums_and_types() {
        for (field, invalid) in [
            ("status", json!("accepted")),
            ("status", json!("Unknown")),
            ("status", json!(null)),
            ("status", json!(123)),
            ("currentTime", json!(null)),
            ("currentTime", json!(123)),
            ("interval", json!(null)),
            ("interval", json!("300")),
            ("interval", json!(true)),
            ("interval", json!(1.5)),
            ("interval", json!(9_223_372_036_854_775_808_u64)),
        ] {
            let mut value = valid_response();
            value[field] = invalid;
            assert!(
                serde_json::from_value::<BootNotificationResponse>(value).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn response_validates_and_preserves_time_format() -> Result<(), serde_json::Error> {
        for time in ["2026-12-02T10:00:00Z", "2026-12-02T18:00:00.123+08:00"] {
            let mut value = valid_response();
            value["currentTime"] = json!(time);
            let response: BootNotificationResponse = serde_json::from_value(value.clone())?;
            assert_eq!(serde_json::to_value(response)?, value);
        }
        for time in [
            "invalid",
            "2026-02-29T10:00:00Z",
            "2026-12-02T10:00:00",
            "2026-12-02 10:00:00Z",
        ] {
            let mut value = valid_response();
            value["currentTime"] = json!(time);
            assert!(
                serde_json::from_value::<BootNotificationResponse>(value).is_err(),
                "{time}"
            );
        }
        Ok(())
    }

    #[test]
    fn interval_accepts_signed_integer_range_without_scheduling_policy()
    -> Result<(), serde_json::Error> {
        for interval in [i64::MIN, -1, 0, 300, 4_294_967_296, i64::MAX] {
            let mut value = valid_response();
            value["interval"] = json!(interval);
            let response: BootNotificationResponse = serde_json::from_value(value.clone())?;
            assert_eq!(response.interval, interval);
            assert_eq!(serde_json::to_value(response)?, value);
        }
        Ok(())
    }

    #[test]
    fn response_rejects_unknown_fields_and_non_objects() {
        let mut extra = valid_response();
        extra["extra"] = json!(1);
        for value in [
            extra,
            json!(null),
            json!(["Accepted", "2026-12-02T10:00:00Z", 300]),
        ] {
            assert!(serde_json::from_value::<BootNotificationResponse>(value).is_err());
        }
    }
}
