//! Stable error categories shared by hosts; never infer permission from a message.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Code {
    VersionMismatch,
    StaleSession,
    Unavailable,
    InvalidRequest,
    PermissionDenied,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Info {
    pub code: Code,
    pub message: String,
}
impl Info {
    pub fn unavailable(message: String) -> Self {
        Self {
            code: Code::Unavailable,
            message,
        }
    }
}
impl From<crate::state::Error> for Info {
    fn from(error: crate::state::Error) -> Self {
        use crate::state::Error;
        let code = match &error {
            Error::Version => Code::VersionMismatch,
            Error::StaleSession => Code::StaleSession,
            Error::Permission => Code::PermissionDenied,
            Error::Range | Error::Packet | Error::Json(_) => Code::InvalidRequest,
            _ => Code::Unavailable,
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}
impl From<std::io::Error> for Info {
    fn from(error: std::io::Error) -> Self {
        Self::unavailable(error.to_string())
    }
}
impl From<&str> for Info {
    fn from(message: &str) -> Self {
        Self {
            code: Code::InvalidRequest,
            message: message.into(),
        }
    }
}
