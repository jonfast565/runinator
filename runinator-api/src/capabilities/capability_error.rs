use super::CapabilityErrorKind;
use crate::ApiError;

/// Capability failure retaining status and retry hints without exposing transport types.
#[derive(Debug, thiserror::Error)]
#[error("API009 - capability request failed: {message}")]
pub struct CapabilityError {
    pub kind: CapabilityErrorKind,
    pub status: Option<u16>,
    pub retry_after_seconds: Option<u64>,
    pub message: String,
}

impl CapabilityError {
    pub fn new(kind: CapabilityErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            status: None,
            retry_after_seconds: None,
            message: message.into(),
        }
    }
    pub fn response(status: u16, message: impl Into<String>) -> Self {
        Self {
            status: Some(status),
            ..Self::new(
                if status >= 500 {
                    CapabilityErrorKind::Unavailable
                } else {
                    CapabilityErrorKind::Rejected
                },
                message,
            )
        }
    }
    pub fn is_transient(&self) -> bool {
        matches!(
            self.kind,
            CapabilityErrorKind::Timeout | CapabilityErrorKind::Unavailable
        )
    }
}

impl From<ApiError> for CapabilityError {
    fn from(error: ApiError) -> Self {
        use CapabilityErrorKind::*;
        match error {
            ApiError::Http {
                status, message, ..
            } => Self::response(status.as_u16(), message),
            ApiError::Request(error) => Self::new(
                if error.is_timeout() {
                    Timeout
                } else {
                    Unavailable
                },
                error.to_string(),
            ),
            ApiError::Discovery(error) => Self::new(Unavailable, error.to_string()),
            ApiError::CircuitOpen {
                target,
                retry_after_seconds,
            } => Self {
                retry_after_seconds: Some(retry_after_seconds),
                ..Self::new(Unavailable, format!("circuit for {target} is open"))
            },
            error => Self::new(InvalidResponse, error.to_string()),
        }
    }
}

impl runinator_platform::errors::EngineErrors for CapabilityError {
    fn error_dictionary() -> &'static [runinator_platform::errors::ErrorDescriptor] {
        crate::error::DICTIONARY
    }
}
