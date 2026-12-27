use serde::Serialize;
use ts_rs::TS;

pub const ACCESS_DENIED: &str = "accessDenied";
pub const NOT_FOUND: &str = "notFound";
pub const INVALID_INPUT: &str = "invalidInput";
pub const UNSUPPORTED: &str = "unsupported";
pub const IO_ERROR: &str = "io";
pub const INTERNAL: &str = "internal";
pub const GENERIC: &str = "generic";

/// Structured command error: localized human message plus a stable machine-readable code.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn access_denied(message: impl Into<String>) -> Self {
        Self::new(ACCESS_DENIED, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(NOT_FOUND, message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(INVALID_INPUT, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(UNSUPPORTED, message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(IO_ERROR, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(INTERNAL, message)
    }

    pub fn denied() -> Self {
        Self::access_denied(crate::win::util::access_denied_hint())
    }
}

impl From<String> for AppError {
    fn from(message: String) -> Self {
        Self::new(GENERIC, message)
    }
}

impl From<&str> for AppError {
    fn from(message: &str) -> Self {
        Self::new(GENERIC, message)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;
