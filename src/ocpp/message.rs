//! OCPP-J 外層訊息。此層只檢查 envelope，不決定 action 的業務行為。
use serde::ser::SerializeTuple;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use super::error::OcppError;

// OCPP-J 1.6 §4.1.4: UniqueId 最多 36 個字元。
fn validate_message_id(message_id: &str) -> Result<(), OcppError> {
    if message_id.chars().count() > 36 {
        Err(OcppError::InvalidMessageId(message_id.to_owned()))
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OcppMessage {
    Call {
        message_id: String,
        action: String,
        payload: Map<String, Value>,
    },
    CallResult {
        message_id: String,
        payload: Map<String, Value>,
    },
    CallError {
        message_id: String,
        error_code: String,
        error_description: String,
        error_details: Map<String, Value>,
    },
}

pub(crate) fn message_type(value: &Value) -> Result<u64, OcppError> {
    value
        .as_array()
        .and_then(|array| array.first())
        .and_then(Value::as_u64)
        .ok_or(OcppError::InvalidMessageFormat)
}

fn take_string(values: &mut std::vec::IntoIter<Value>) -> Result<String, OcppError> {
    match values.next() {
        Some(Value::String(value)) => Ok(value),
        _ => Err(OcppError::InvalidMessageFormat),
    }
}

fn take_object(values: &mut std::vec::IntoIter<Value>) -> Result<Map<String, Value>, OcppError> {
    match values.next() {
        Some(Value::Object(value)) => Ok(value),
        _ => Err(OcppError::InvalidPayload),
    }
}

impl TryFrom<Value> for OcppMessage {
    type Error = OcppError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        let kind = message_type(&value)?;
        let expected_length = match kind {
            2 => 4,
            3 => 3,
            4 => 5,
            _ => return Err(OcppError::InvalidMessageType(kind)),
        };
        let Value::Array(array) = value else {
            return Err(OcppError::InvalidMessageFormat);
        };
        if array.len() != expected_length {
            return Err(OcppError::InvalidMessageFormat);
        }

        // into_iter 移交每個欄位的所有權，不複製字串或 JSON object。
        let mut fields = array.into_iter();
        fields.next();
        let message_id = take_string(&mut fields)?;
        validate_message_id(&message_id)?;
        match kind {
            2 => Ok(Self::Call {
                message_id,
                action: take_string(&mut fields)?,
                payload: take_object(&mut fields)?,
            }),
            3 => Ok(Self::CallResult {
                message_id,
                payload: take_object(&mut fields)?,
            }),
            4 => Ok(Self::CallError {
                message_id,
                error_code: take_string(&mut fields)?,
                error_description: take_string(&mut fields)?,
                error_details: take_object(&mut fields)?,
            }),
            _ => Err(OcppError::InvalidMessageType(kind)),
        }
    }
}

pub fn parse_ocpp_message(json: &str) -> Result<OcppMessage, OcppError> {
    OcppMessage::try_from(serde_json::from_str::<Value>(json)?)
}

impl<'de> Deserialize<'de> for OcppMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(Value::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl Serialize for OcppMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let message_id = match self {
            Self::Call { message_id, .. }
            | Self::CallResult { message_id, .. }
            | Self::CallError { message_id, .. } => message_id,
        };
        validate_message_id(message_id).map_err(serde::ser::Error::custom)?;
        match self {
            Self::Call {
                message_id,
                action,
                payload,
            } => {
                let mut tuple = serializer.serialize_tuple(4)?;
                tuple.serialize_element(&2_u8)?;
                tuple.serialize_element(message_id)?;
                tuple.serialize_element(action)?;
                tuple.serialize_element(payload)?;
                tuple.end()
            }
            Self::CallResult {
                message_id,
                payload,
            } => {
                let mut tuple = serializer.serialize_tuple(3)?;
                tuple.serialize_element(&3_u8)?;
                tuple.serialize_element(message_id)?;
                tuple.serialize_element(payload)?;
                tuple.end()
            }
            Self::CallError {
                message_id,
                error_code,
                error_description,
                error_details,
            } => {
                let mut tuple = serializer.serialize_tuple(5)?;
                tuple.serialize_element(&4_u8)?;
                tuple.serialize_element(message_id)?;
                tuple.serialize_element(error_code)?;
                tuple.serialize_element(error_description)?;
                tuple.serialize_element(error_details)?;
                tuple.end()
            }
        }
    }
}
