use chargesim::ocpp::authorize::{AuthorizationStatus, AuthorizeRequest, AuthorizeResponse};
use chargesim::ocpp::error::OcppError;
use chargesim::ocpp::heartbeat::{HeartbeatRequest, HeartbeatResponse};
use chargesim::ocpp::message::{OcppMessage, parse_ocpp_message};
use chargesim::ocpp::parser::parse_ocpp_response;
use chargesim::ocpp::status_notification::{StatusNotificationRequest, StatusNotificationResponse};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn call_envelopes_wrap_the_three_request_models() -> TestResult {
    let authorize = AuthorizeRequest {
        id_tag: "SIM0000000001".to_owned(),
    };
    let status: StatusNotificationRequest = serde_json::from_value(json!({
        "connectorId":1,"errorCode":"NoError","status":"Available"
    }))?;
    for (action, payload) in [
        ("Heartbeat", serde_json::to_value(HeartbeatRequest {})?),
        ("StatusNotification", serde_json::to_value(status)?),
        ("Authorize", serde_json::to_value(authorize)?),
    ] {
        let message = OcppMessage::Call {
            message_id: "request-001".to_owned(),
            action: action.to_owned(),
            payload: serde_json::from_value(payload.clone())?,
        };
        let expected = json!([2, "request-001", action, payload]);
        assert_eq!(serde_json::to_value(&message)?, expected);
        assert_eq!(parse_ocpp_message(&expected.to_string())?, message);
    }
    Ok(())
}

#[test]
fn all_three_envelope_kinds_roundtrip() -> TestResult {
    for value in [
        json!([2, "id", "Heartbeat", {}]),
        json!([3,"id",{"currentTime":"2026-12-02T10:00:00Z"}]),
        json!([4,"id","NotImplemented","Unsupported action",{"action":"Unknown"}]),
    ] {
        let message = parse_ocpp_message(&value.to_string())?;
        let serde_message: OcppMessage = serde_json::from_value(value.clone())?;
        assert_eq!(message, serde_message);
        assert_eq!(serde_json::to_value(message)?, value);
    }
    Ok(())
}

#[test]
fn heartbeat_callresult_uses_the_generic_parser() -> TestResult {
    let response: HeartbeatResponse = parse_ocpp_response(
        r#"[3,"heartbeat-001",{"currentTime":"2026-12-02T10:00:00Z"}]"#,
        "heartbeat-001",
    )?;
    assert_eq!(response.current_time.as_str(), "2026-12-02T10:00:00Z");
    Ok(())
}

#[test]
fn status_notification_callresult_uses_the_generic_parser() -> TestResult {
    let response: StatusNotificationResponse =
        parse_ocpp_response(r#"[3,"status-001",{}]"#, "status-001")?;
    assert_eq!(serde_json::to_value(response)?, json!({}));
    Ok(())
}

#[test]
fn authorize_callresult_uses_the_generic_parser() -> TestResult {
    let response: AuthorizeResponse = parse_ocpp_response(
        r#"[3,"authorize-001",{"idTagInfo":{"status":"Accepted"}}]"#,
        "authorize-001",
    )?;
    assert_eq!(response.id_tag_info.status, AuthorizationStatus::Accepted);
    Ok(())
}

#[test]
fn callerror_stays_separate_from_success_payloads() -> TestResult {
    let input = r#"[4,"id","SecurityError","Denied",{}]"#;
    let message = parse_ocpp_message(input)?;
    assert!(
        matches!(message, OcppMessage::CallError { message_id, error_code, error_description, error_details }
        if message_id == "id" && error_code == "SecurityError" && error_description == "Denied" && error_details.is_empty())
    );
    assert!(matches!(
        parse_ocpp_response::<AuthorizeResponse>(input, "id"),
        Err(OcppError::InvalidMessageType(4))
    ));
    Ok(())
}

#[test]
fn generic_response_parser_rejects_call() {
    assert!(matches!(
        parse_ocpp_response::<HeartbeatResponse>(r#"[2,"id","Heartbeat",{}]"#, "id"),
        Err(OcppError::InvalidMessageType(2))
    ));
}

#[test]
fn envelopes_reject_wrong_lengths_and_non_array_values() {
    for value in [
        json!({}),
        json!(null),
        json!([]),
        json!([2]),
        json!([2, "id", "Heartbeat"]),
        json!([2, "id", "Heartbeat", {}, {}]),
        json!([3, "id"]),
        json!([3, "id", {}, {}]),
        json!([4, "id", "InternalError", "description"]),
        json!([4, "id", "InternalError", "description", {}, {}]),
    ] {
        assert!(
            matches!(
                parse_ocpp_message(&value.to_string()),
                Err(OcppError::InvalidMessageFormat)
            ),
            "{value}"
        );
    }
}

#[test]
fn envelopes_reject_wrong_header_field_types() {
    for value in [
        json!(["3", "id", {}]),
        json!([-1, "id", {}]),
        json!([3.5, "id", {}]),
        json!([true, "id", {}]),
        json!([2, null, "Heartbeat", {}]),
        json!([3, 123, {}]),
        json!([4, false, "InternalError", "description", {}]),
        json!([2, "id", 123, {}]),
        json!([4, "id", null, "description", {}]),
        json!([4, "id", "InternalError", 123, {}]),
    ] {
        assert!(
            matches!(
                parse_ocpp_message(&value.to_string()),
                Err(OcppError::InvalidMessageFormat)
            ),
            "{value}"
        );
    }
}

#[test]
fn all_payload_and_error_details_positions_require_objects() {
    for invalid in [
        json!(null),
        json!([]),
        json!("text"),
        json!(123),
        json!(true),
    ] {
        // clone 僅用於讓三個獨立測試案例共用同一個異常輸入。
        for value in [
            json!([2, "id", "Heartbeat", invalid.clone()]),
            json!([3, "id", invalid.clone()]),
            json!([4, "id", "InternalError", "description", invalid.clone()]),
        ] {
            assert!(
                matches!(
                    parse_ocpp_message(&value.to_string()),
                    Err(OcppError::InvalidPayload)
                ),
                "{value}"
            );
        }
    }
}

#[test]
fn envelopes_reject_invalid_json_and_unknown_message_types() {
    assert!(matches!(
        parse_ocpp_message("["),
        Err(OcppError::InvalidJson)
    ));
    assert!(matches!(
        parse_ocpp_message(r#"[99,"id",{}]"#),
        Err(OcppError::InvalidMessageType(99))
    ));
}

#[test]
fn generic_parser_preserves_id_and_payload_errors() {
    assert!(
        matches!(parse_ocpp_response::<HeartbeatResponse>(r#"[3,"other",{}]"#,"id"),
        Err(OcppError::InvalidMessageId(id)) if id == "other")
    );
    for input in [r#"[3,"id",{}]"#, r#"[3,"id",{"currentTime":"invalid"}]"#] {
        assert!(matches!(
            parse_ocpp_response::<HeartbeatResponse>(input, "id"),
            Err(OcppError::InvalidPayload)
        ));
    }
    assert!(matches!(
        parse_ocpp_response::<StatusNotificationResponse>(r#"[3,"id",{"extra":1}]"#, "id"),
        Err(OcppError::InvalidPayload)
    ));
    assert!(matches!(
        parse_ocpp_response::<AuthorizeResponse>(
            r#"[3,"id",{"idTagInfo":{"status":"Unknown"}}]"#,
            "id"
        ),
        Err(OcppError::InvalidPayload)
    ));
}

#[test]
fn returned_response_owns_data_after_input_is_dropped() -> TestResult {
    let response: HeartbeatResponse = {
        let input = String::from(r#"[3,"id",{"currentTime":"2026-12-02T10:00:00Z"}]"#);
        parse_ocpp_response(&input, "id")?
    };
    assert_eq!(response.current_time.as_str(), "2026-12-02T10:00:00Z");
    Ok(())
}

#[test]
fn parsed_call_payload_can_be_deserialized_into_its_action_model() -> TestResult {
    let message = parse_ocpp_message(r#"[2,"id","Authorize",{"idTag":"SIM0000000001"}]"#)?;
    match message {
        OcppMessage::Call {
            action, payload, ..
        } => {
            assert_eq!(action, "Authorize");
            let request: AuthorizeRequest = serde_json::from_value(Value::Object(payload))?;
            assert_eq!(request.id_tag, "SIM0000000001");
        }
        _ => panic!("測試固定 CALL fixture 必須解析為 Call"),
    }
    Ok(())
}

#[test]
fn message_ids_enforce_the_36_character_limit_for_every_envelope() -> TestResult {
    for id in ["A".repeat(36), "充".repeat(36)] {
        for value in [
            json!([2, id, "Heartbeat", {}]),
            json!([3, id, {}]),
            json!([4, id, "InternalError", "", {}]),
        ] {
            let message = parse_ocpp_message(&value.to_string())?;
            assert_eq!(serde_json::to_value(message)?, value);
        }
    }
    let too_long = "充".repeat(37);
    for value in [
        json!([2, too_long, "Heartbeat", {}]),
        json!([3, too_long, {}]),
        json!([4, too_long, "InternalError", "", {}]),
    ] {
        assert!(
            matches!(parse_ocpp_message(&value.to_string()),Err(OcppError::InvalidMessageId(id)) if id == too_long)
        );
    }
    for message in [
        OcppMessage::Call {
            message_id: too_long.clone(),
            action: "Heartbeat".to_owned(),
            payload: Default::default(),
        },
        OcppMessage::CallResult {
            message_id: too_long.clone(),
            payload: Default::default(),
        },
        OcppMessage::CallError {
            message_id: too_long,
            error_code: "InternalError".to_owned(),
            error_description: String::new(),
            error_details: Default::default(),
        },
    ] {
        assert!(serde_json::to_value(message).is_err());
    }
    Ok(())
}

#[test]
fn boot_notification_call_roundtrips_through_request_model() -> TestResult {
    use chargesim::ocpp::boot_notification::BootNotificationRequest;
    let value = json!([2, "boot-001", "BootNotification", {
        "chargePointVendor":"SIM", "chargePointModel":"Model-A",
        "chargeBoxSerialNumber":"BOX001", "meterSerialNumber":"M001"
    }]);
    let message = parse_ocpp_message(&value.to_string())?;
    assert_eq!(serde_json::to_value(&message)?, value);
    match message {
        OcppMessage::Call {
            action, payload, ..
        } => {
            assert_eq!(action, "BootNotification");
            let request: BootNotificationRequest = serde_json::from_value(Value::Object(payload))?;
            assert_eq!(request.charge_box_serial_number.as_deref(), Some("BOX001"));
            assert_eq!(serde_json::to_value(request)?, value[3]);
        }
        _ => panic!("測試固定 CALL fixture 必須解析為 Call"),
    }
    Ok(())
}

#[test]
fn boot_notification_callresult_owns_validated_time_and_signed_interval() -> TestResult {
    use chargesim::ocpp::boot_notification::{BootNotificationResponse, RegistrationStatus};
    let response: BootNotificationResponse = {
        let input = json!([3, "boot-001", {
            "status":"Pending", "currentTime":"2026-12-02T18:00:00+08:00", "interval":-1
        }])
        .to_string();
        parse_ocpp_response(&input, "boot-001")?
    };
    assert_eq!(response.status, RegistrationStatus::Pending);
    assert_eq!(response.current_time.as_str(), "2026-12-02T18:00:00+08:00");
    assert_eq!(response.interval, -1);
    Ok(())
}

#[test]
fn boot_notification_invalid_payloads_map_to_ocpp_errors() {
    use chargesim::ocpp::boot_notification::BootNotificationResponse;
    for payload in [
        json!({"status":"Accepted","currentTime":"invalid","interval":300}),
        json!({"status":"Accepted","currentTime":"2026-12-02T10:00:00Z","interval":300,"extra":1}),
        json!({"status":"Unknown","currentTime":"2026-12-02T10:00:00Z","interval":300}),
        json!({"status":"Accepted","interval":300}),
    ] {
        let input = json!([3, "boot-001", payload]).to_string();
        assert!(matches!(
            parse_ocpp_response::<BootNotificationResponse>(&input, "boot-001"),
            Err(OcppError::InvalidPayload)
        ));
    }
    assert!(matches!(
        parse_ocpp_response::<BootNotificationResponse>(
            r#"[4,"boot-001","InternalError","Failed",{}]"#,
            "boot-001"
        ),
        Err(OcppError::InvalidMessageType(4))
    ));
}
