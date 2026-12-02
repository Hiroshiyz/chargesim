use serde::de::DeserializeOwned;
use serde_json::Value;

use super::error::OcppError;
use super::message::{OcppMessage, message_type};

/// 解析 CALLRESULT 的 payload；CALL 與 CALLERROR 應由各自的分支處理。
pub fn parse_ocpp_response<T: DeserializeOwned>(
    json: &str,
    expected_message_id: &str,
) -> Result<T, OcppError> {
    let value: Value = serde_json::from_str(json)?;
    // 保留既有行為：先拒絕其他訊息類別，再套用 CALLRESULT 格式驗證。
    let kind = message_type(&value)?;
    if kind != 3 {
        return Err(OcppError::InvalidMessageType(kind));
    }
    let OcppMessage::CallResult {
        message_id,
        payload,
    } = OcppMessage::try_from(value)?
    else {
        return Err(OcppError::InvalidMessageType(kind));
    };
    if message_id != expected_message_id {
        return Err(OcppError::InvalidMessageId(message_id));
    }
    serde_json::from_value(Value::Object(payload)).map_err(|_| OcppError::InvalidPayload)
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;
    use crate::ocpp::boot_notification::{BootNotificationResponse, RegistrationStatus};

    #[test]
    fn parses_boot_registration_statuses() -> Result<(), OcppError> {
        for status in ["Accepted", "Pending", "Rejected"] {
            let message = json!([3, "boot-001", {
                "status": status,
                "currentTime": "2026-11-23T03:00:00Z",
                "interval": 300
            }]);
            let response =
                parse_ocpp_response::<BootNotificationResponse>(&message.to_string(), "boot-001")?;

            assert!(matches!(
                (status, response.status),
                ("Accepted", RegistrationStatus::Accepted)
                    | ("Pending", RegistrationStatus::Pending)
                    | ("Rejected", RegistrationStatus::Rejected)
            ));
            assert_eq!(response.current_time.as_str(), "2026-11-23T03:00:00Z");
            assert_eq!(response.interval, 300);
        }
        Ok(())
    }

    #[test]
    fn parses_another_owned_response_type() -> Result<(), OcppError> {
        #[derive(Debug, Deserialize, PartialEq)]
        struct ExampleResponse {
            message: String,
        }

        // 讓輸入離開作用域，驗證回傳值不借用輸入 JSON。
        let response = {
            let input = String::from(r#"[3,"example-001",{"message":"hello"}]"#);
            parse_ocpp_response::<ExampleResponse>(&input, "example-001")?
        };
        assert_eq!(response.message, "hello");
        Ok(())
    }

    #[test]
    fn accepts_an_empty_object_payload() -> Result<(), OcppError> {
        let response = parse_ocpp_response::<Value>(r#"[3,"id",{}]"#, "id")?;
        assert_eq!(response, json!({}));
        Ok(())
    }

    #[test]
    fn rejects_invalid_json() {
        for input in ["", "[", r#"[3,"id",{}] trailing"#] {
            assert!(
                matches!(
                    parse_ocpp_response::<Value>(input, "id"),
                    Err(OcppError::InvalidJson)
                ),
                "input: {input}"
            );
        }
    }

    #[test]
    fn rejects_non_array_messages() {
        for input in ["{}", "null", "3", r#""response""#] {
            assert!(
                matches!(
                    parse_ocpp_response::<Value>(input, "id"),
                    Err(OcppError::InvalidMessageFormat)
                ),
                "input: {input}"
            );
        }
    }

    #[test]
    fn rejects_invalid_callresult_lengths() {
        for input in ["[]", "[3]", r#"[3,"id"]"#, r#"[3,"id",{},{}]"#] {
            assert!(
                matches!(
                    parse_ocpp_response::<Value>(input, "id"),
                    Err(OcppError::InvalidMessageFormat)
                ),
                "input: {input}"
            );
        }
    }

    #[test]
    fn rejects_call_as_a_different_message_type() {
        assert!(matches!(
            parse_ocpp_response::<Value>(r#"[2,"id","BootNotification",{}]"#, "id"),
            Err(OcppError::InvalidMessageType(2))
        ));
    }

    #[test]
    fn rejects_callerror_as_a_different_message_type() {
        assert!(matches!(
            parse_ocpp_response::<Value>(
                r#"[4,"id","NotImplemented","Unsupported action",{}]"#,
                "id"
            ),
            Err(OcppError::InvalidMessageType(4))
        ));
    }

    #[test]
    fn rejects_unknown_message_type() {
        assert!(matches!(
            parse_ocpp_response::<Value>(r#"[99,"id",{}]"#, "id"),
            Err(OcppError::InvalidMessageType(99))
        ));
    }

    #[test]
    fn rejects_invalid_message_type_values() {
        for message_type in [json!("3"), json!(null), json!(-1), json!(3.5), json!(true)] {
            let input = json!([message_type, "id", {}]).to_string();
            assert!(
                matches!(
                    parse_ocpp_response::<Value>(&input, "id"),
                    Err(OcppError::InvalidMessageFormat)
                ),
                "input: {input}"
            );
        }
    }

    #[test]
    fn rejects_non_string_message_ids() {
        for id in [json!(123), json!(null), json!({}), json!(true)] {
            let input = json!([3, id, {}]).to_string();
            assert!(
                matches!(
                    parse_ocpp_response::<Value>(&input, "id"),
                    Err(OcppError::InvalidMessageFormat)
                ),
                "input: {input}"
            );
        }
    }

    #[test]
    fn rejects_mismatched_message_id() {
        assert!(matches!(
            parse_ocpp_response::<Value>(r#"[3,"other-id",{}]"#, "id"),
            Err(OcppError::InvalidMessageId(id)) if id == "other-id"
        ));
    }

    #[test]
    fn rejects_non_object_payloads_even_for_value() {
        for payload in [
            json!(null),
            json!([]),
            json!("text"),
            json!(42),
            json!(true),
        ] {
            let input = json!([3, "id", payload]).to_string();
            assert!(
                matches!(
                    parse_ocpp_response::<Value>(&input, "id"),
                    Err(OcppError::InvalidPayload)
                ),
                "input: {input}"
            );
        }
    }

    #[test]
    fn rejects_invalid_boot_payloads() {
        let valid = json!({
            "status": "Accepted",
            "currentTime": "2026-11-23T03:00:00Z",
            "interval": 300
        });
        for field in ["status", "currentTime", "interval"] {
            let mut payload = valid.clone();
            // 測試刻意建立缺少必要欄位的 payload。
            if let Some(object) = payload.as_object_mut() {
                object.remove(field);
            }
            let input = json!([3, "id", payload]).to_string();
            assert!(
                matches!(
                    parse_ocpp_response::<BootNotificationResponse>(&input, "id"),
                    Err(OcppError::InvalidPayload)
                ),
                "missing field: {field}"
            );
        }

        for (field, invalid) in [
            ("status", json!("Unknown")),
            ("status", json!(123)),
            ("currentTime", json!(123)),
            ("interval", json!("300")),
            ("interval", json!(1.5)),
            ("interval", json!(9_223_372_036_854_775_808_u64)),
        ] {
            // clone 讓各個測試案例從相同的有效資料獨立開始。
            let mut payload = valid.clone();
            payload[field] = invalid;
            let input = json!([3, "id", payload]).to_string();
            assert!(
                matches!(
                    parse_ocpp_response::<BootNotificationResponse>(&input, "id"),
                    Err(OcppError::InvalidPayload)
                ),
                "input: {input}"
            );
        }
    }
}
