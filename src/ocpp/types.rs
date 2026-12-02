//! 共用型別；欄位限制依 OCA OCPP 1.6 官方 JSON Schema（2019-12）。
use chrono::DateTime;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Serde 的 struct 預設也接受陣列；Protocol Models 必須先確認是 JSON object。
pub(crate) fn deserialize_object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let object = serde_json::Map::<String, serde_json::Value>::deserialize(deserializer)?;
    serde_json::from_value(serde_json::Value::Object(object)).map_err(serde::de::Error::custom)
}

/// 已驗證的 RFC 3339 時間；保留原始時區與小數秒表示。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Timestamp(String);

impl Timestamp {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Timestamp {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        // RFC 3339 要求 T/t 分隔日期與時間；不接受寬鬆解析器容許的空白。
        if !matches!(value.as_bytes().get(10), Some(b'T' | b't')) {
            return Err("時間必須使用 RFC 3339 格式".to_owned());
        }
        DateTime::parse_from_rfc3339(&value).map_err(|error| error.to_string())?;
        Ok(Self(value))
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// 配合欄位上的 default：缺席為 None，存在時必須是有效 T（不接受 null）。
pub(crate) fn deserialize_present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

fn check_length(value: &str, max: usize) -> Result<(), String> {
    if value.chars().count() > max {
        Err(format!("字串不得超過 {max} 個字元"))
    } else {
        Ok(())
    }
}

pub(crate) mod id_tag {
    use super::*;

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        let value = String::deserialize(deserializer)?;
        check_length(&value, 20).map_err(serde::de::Error::custom)?;
        Ok(value)
    }

    pub fn serialize<S: Serializer>(value: &str, serializer: S) -> Result<S::Ok, S::Error> {
        check_length(value, 20).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(value)
    }
}

// const MAX 共用同一套長度檢查，不建立額外的欄位型別。
pub(crate) fn deserialize_string<'de, D: Deserializer<'de>, const MAX: usize>(
    deserializer: D,
) -> Result<String, D::Error> {
    let value = String::deserialize(deserializer)?;
    check_length(&value, MAX).map_err(serde::de::Error::custom)?;
    Ok(value)
}

pub(crate) fn serialize_string<S: Serializer, const MAX: usize>(
    value: &str,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    check_length(value, MAX).map_err(serde::ser::Error::custom)?;
    serializer.serialize_str(value)
}

pub(crate) fn deserialize_optional_string<'de, D: Deserializer<'de>, const MAX: usize>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let value = String::deserialize(deserializer)?;
    check_length(&value, MAX).map_err(serde::de::Error::custom)?;
    Ok(Some(value))
}

pub(crate) fn serialize_optional_string<S: Serializer, const MAX: usize>(
    value: &Option<String>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => {
            check_length(value, MAX).map_err(serde::ser::Error::custom)?;
            serializer.serialize_str(value)
        }
        None => serializer.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_preserve_valid_rfc3339_strings() -> Result<(), serde_json::Error> {
        for value in [
            "2026-12-02T10:00:00Z",
            "2026-12-02T18:00:00.123456789+08:00",
            "2024-02-29t10:00:00z",
        ] {
            let timestamp: Timestamp = serde_json::from_value(serde_json::json!(value))?;
            assert_eq!(timestamp.as_str(), value);
            assert_eq!(serde_json::to_value(timestamp)?, value);
        }
        Ok(())
    }

    #[test]
    fn timestamps_reject_invalid_dates_and_missing_timezones() {
        for value in [
            "2026-02-29T10:00:00Z",
            "2026-13-02T10:00:00Z",
            "2026-12-02T25:00:00Z",
            "2026-12-02T10:00:00",
            "2026-12-02 10:00:00Z",
            "2026-12-02",
            "invalid",
        ] {
            assert!(Timestamp::try_from(value.to_owned()).is_err(), "{value}");
        }
    }
}
