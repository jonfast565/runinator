use super::*;

/// Startup errors produced before a concrete broker is available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrokerBuildError {
    InvalidEndpoint { endpoint: String, message: String },
    UnknownBackend(String),
    Backend { backend: String, message: String },
    Capability { backend: String, message: String },
}

impl fmt::Display for BrokerBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndpoint { endpoint, message } => {
                write!(f, "invalid broker endpoint '{endpoint}': {message}")
            }
            Self::UnknownBackend(backend) => write!(f, "unknown broker backend '{backend}'"),
            Self::Backend { backend, message } => {
                write!(f, "broker backend '{backend}': {message}")
            }
            Self::Capability { backend, message } => {
                write!(
                    f,
                    "broker backend '{backend}' does not support required channels: {message}"
                )
            }
        }
    }
}

impl Error for BrokerBuildError {}
