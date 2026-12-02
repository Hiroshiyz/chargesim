//! OCA schemas: Heartbeat.json / HeartbeatResponse.json (2019-12).
use serde::{Deserialize, Serialize};

use super::types::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeartbeatRequest {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartbeatResponse {
    pub current_time: Timestamp,
}

impl<'de> Deserialize<'de> for HeartbeatRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {}
        let _: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {})
    }
}

impl<'de> Deserialize<'de> for HeartbeatResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            current_time: Timestamp,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            current_time: fields.current_time,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_is_an_empty_object() -> Result<(), serde_json::Error> {
        let request: HeartbeatRequest = serde_json::from_str("{}")?;
        assert_eq!(serde_json::to_value(request)?, json!({}));
        for invalid in ["null", "[]", r#"{"unexpected":true}"#] {
            assert!(serde_json::from_str::<HeartbeatRequest>(invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn response_roundtrips() -> Result<(), serde_json::Error> {
        let value = json!({"currentTime":"2026-12-02T10:00:00Z"});
        let response: HeartbeatResponse = serde_json::from_value(value.clone())?;
        assert_eq!(response.current_time.as_str(), "2026-12-02T10:00:00Z");
        assert_eq!(serde_json::to_value(response)?, value);
        Ok(())
    }

    #[test]
    fn response_rejects_missing_invalid_and_unknown_fields() {
        for value in [
            json!({}),
            json!({"currentTime":null}),
            json!({"currentTime":123}),
            json!({"currentTime":"2026-12-02T10:00:00"}),
            json!({"currentTime":"2026-12-02T10:00:00Z","extra":1}),
        ] {
            assert!(serde_json::from_value::<HeartbeatResponse>(value).is_err());
        }
    }
}
