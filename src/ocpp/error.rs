use std::fmt;
#[derive(Debug)]
pub enum OcppError {
    InvalidJson,
    InvalidMessageFormat,
    InvalidMessageType(u64),
    InvalidMessageId(String),
    MissingPayload,
    InvalidPayload,
}

impl fmt::Display for OcppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson => write!(f, "無效的JSON格式"),
            Self::InvalidMessageFormat => {
                write!(f, "無效的 OCPP Message 格式")
            }
            Self::InvalidMessageType(value) => {
                write!(f, "無效的訊息類別:{value}")
            }
            Self::InvalidMessageId(id) => {
                write!(f, "無效的訊息 ID : {id}")
            }
            Self::MissingPayload => write!(f, "缺少 payload"),
            Self::InvalidPayload => write!(f, "無效的 payload"),
        }
    }
}
impl std::error::Error for OcppError {}

impl From<serde_json::Error> for OcppError {
    fn from(_error: serde_json::Error) -> Self {
        OcppError::InvalidJson
    }
}
