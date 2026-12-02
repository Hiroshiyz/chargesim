//! OCA schemas: Authorize.json / AuthorizeResponse.json (2019-12).
use super::types::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizeRequest {
    #[serde(serialize_with = "super::types::id_tag::serialize")]
    pub id_tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizeResponse {
    pub id_tag_info: IdTagInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdTagInfo {
    pub status: AuthorizationStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expiry_date: Option<Timestamp>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::types::serialize_optional_string::<_, 20>"
    )]
    pub parent_id_tag: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthorizationStatus {
    Accepted,
    Blocked,
    Expired,
    Invalid,
    ConcurrentTx,
}

impl<'de> Deserialize<'de> for AuthorizeRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            #[serde(deserialize_with = "super::types::id_tag::deserialize")]
            id_tag: String,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            id_tag: fields.id_tag,
        })
    }
}

impl<'de> Deserialize<'de> for AuthorizeResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            id_tag_info: IdTagInfo,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            id_tag_info: fields.id_tag_info,
        })
    }
}

impl<'de> Deserialize<'de> for IdTagInfo {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Fields {
            status: AuthorizationStatus,
            #[serde(default, deserialize_with = "super::types::deserialize_present_option")]
            expiry_date: Option<Timestamp>,
            #[serde(
                default,
                deserialize_with = "super::types::deserialize_optional_string::<_, 20>"
            )]
            parent_id_tag: Option<String>,
        }
        let fields: Fields = super::types::deserialize_object(deserializer)?;
        Ok(Self {
            status: fields.status,
            expiry_date: fields.expiry_date,
            parent_id_tag: fields.parent_id_tag,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_roundtrips() -> Result<(), serde_json::Error> {
        let value = json!({"idTag":"SIM0000000001"});
        let request: AuthorizeRequest = serde_json::from_value(value.clone())?;
        assert_eq!(request.id_tag, "SIM0000000001");
        assert_eq!(serde_json::to_value(request)?, value);
        Ok(())
    }

    #[test]
    fn request_rejects_missing_invalid_and_unknown_fields() {
        for value in [
            json!({}),
            json!({"idTag":null}),
            json!({"idTag":10}),
            json!({"idTag":"A","extra":1}),
            json!(["A"]),
            json!(null),
        ] {
            assert!(serde_json::from_value::<AuthorizeRequest>(value).is_err());
        }
    }

    #[test]
    fn id_tag_length_counts_characters_in_both_directions() -> Result<(), serde_json::Error> {
        for id in [String::new(), "A".repeat(20), "充".repeat(20)] {
            let value = json!({"idTag":id});
            let request: AuthorizeRequest = serde_json::from_value(value.clone())?;
            assert_eq!(serde_json::to_value(request)?, value);
        }
        for id in ["A".repeat(21), "充".repeat(21)] {
            assert!(serde_json::from_value::<AuthorizeRequest>(json!({"idTag":id})).is_err());
            let request = AuthorizeRequest { id_tag: id };
            assert!(serde_json::to_value(request).is_err());
        }
        Ok(())
    }

    #[test]
    fn response_without_optional_fields_roundtrips() -> Result<(), serde_json::Error> {
        let value = json!({"idTagInfo":{"status":"Accepted"}});
        let response: AuthorizeResponse = serde_json::from_value(value.clone())?;
        assert_eq!(response.id_tag_info.status, AuthorizationStatus::Accepted);
        assert_eq!(response.id_tag_info.expiry_date, None);
        assert_eq!(response.id_tag_info.parent_id_tag, None);
        assert_eq!(serde_json::to_value(response)?, value);
        Ok(())
    }

    #[test]
    fn response_with_optional_fields_roundtrips() -> Result<(), serde_json::Error> {
        let value = json!({"idTagInfo":{
            "status":"Accepted", "expiryDate":"2026-12-02T18:00:00+08:00", "parentIdTag":"PARENT"
        }});
        let response: AuthorizeResponse = serde_json::from_value(value.clone())?;
        assert_eq!(
            response.id_tag_info.parent_id_tag.as_deref(),
            Some("PARENT")
        );
        assert!(response.id_tag_info.expiry_date.is_some());
        assert_eq!(serde_json::to_value(response)?, value);
        Ok(())
    }

    #[test]
    fn response_rejects_missing_required_and_unknown_fields() {
        for value in [
            json!({}),
            json!({"idTagInfo":{}}),
            json!({"idTagInfo":null}),
            json!({"idTagInfo":{"status":"Accepted","extra":1}}),
            json!({"idTagInfo":{"status":"Accepted"},"extra":1}),
            json!({"idTagInfo":["Accepted"]}),
            json!([{"status":"Accepted"}]),
        ] {
            assert!(serde_json::from_value::<AuthorizeResponse>(value).is_err());
        }
    }

    #[test]
    fn authorization_statuses_match_schema_exactly() -> Result<(), serde_json::Error> {
        for (name, expected) in [
            ("Accepted", AuthorizationStatus::Accepted),
            ("Blocked", AuthorizationStatus::Blocked),
            ("Expired", AuthorizationStatus::Expired),
            ("Invalid", AuthorizationStatus::Invalid),
            ("ConcurrentTx", AuthorizationStatus::ConcurrentTx),
        ] {
            let info: IdTagInfo = serde_json::from_value(json!({"status":name}))?;
            assert_eq!(info.status, expected);
            assert_eq!(serde_json::to_value(info)?, json!({"status":name}));
        }
        for invalid in [json!("accepted"), json!("Pending"), json!(123), json!(null)] {
            assert!(serde_json::from_value::<IdTagInfo>(json!({"status":invalid})).is_err());
        }
        Ok(())
    }

    #[test]
    fn optional_fields_reject_null_wrong_types_and_invalid_dates() {
        for (field, invalid) in [
            ("expiryDate", json!(null)),
            ("expiryDate", json!(123)),
            ("expiryDate", json!("2026-02-29T00:00:00Z")),
            ("expiryDate", json!("2026-12-02T10:00:00")),
            ("parentIdTag", json!(null)),
            ("parentIdTag", json!(123)),
        ] {
            let mut value = json!({"status":"Accepted"});
            value[field] = invalid;
            assert!(
                serde_json::from_value::<IdTagInfo>(value).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn parent_id_tag_enforces_length_on_input_and_output() -> Result<(), serde_json::Error> {
        let value = json!({"status":"Accepted","parentIdTag":"充".repeat(20)});
        let mut info: IdTagInfo = serde_json::from_value(value.clone())?;
        assert_eq!(serde_json::to_value(&info)?, value);
        info.parent_id_tag = Some("充".repeat(21));
        assert!(serde_json::to_value(info).is_err());
        assert!(
            serde_json::from_value::<IdTagInfo>(
                json!({"status":"Accepted","parentIdTag":"A".repeat(21)})
            )
            .is_err()
        );
        Ok(())
    }
}
