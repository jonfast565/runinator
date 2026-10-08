/// A service poll failure that preserves its optional upstream retry hint.
pub(super) struct PollError {
    pub(super) message: String,
    pub(super) retry_after_seconds: Option<u64>,
}

impl From<String> for PollError {
    fn from(value: String) -> Self {
        Self {
            message: value,
            retry_after_seconds: None,
        }
    }
}
