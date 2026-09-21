use super::*;

/// Errors from the adapter-host transport. A circuit-open result is distinct from a remote `503`:
/// no request was sent, so engine callers can use the advertised cooldown when rescheduling work.
#[derive(Debug, Error)]
pub enum AdapterClientError {
    #[error("adapter host configuration error: {0}")]
    Configuration(String),
    #[error("adapter host request error: {0}")]
    Request(#[source] reqwest::Error),
    #[error("adapter host returned {status}: {message}")]
    Http {
        status: reqwest::StatusCode,
        message: String,
    },
    #[error("adapter host returned malformed output: {0}")]
    Decode(#[source] reqwest::Error),
    #[error("adapter-host circuit is open; retry after {retry_after_seconds}s")]
    CircuitOpen { retry_after_seconds: u64 },
}
