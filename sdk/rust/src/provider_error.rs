use std::fmt;
/// A package-owned numbered error transported unchanged to Runinator.
#[derive(Debug, Clone)]
pub struct ProviderError {
    pub code: String,
    pub key: String,
    pub message: String,
}
impl ProviderError {
    pub fn new(
        code: impl Into<String>,
        key: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            key: key.into(),
            message: message.into(),
        }
    }
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new("FUNC001", "packages.invalid_request", message)
    }
    pub(crate) fn failed(error: impl fmt::Display) -> Self {
        Self::new("FUNC004", "packages.reported_error", error.to_string())
    }
}
impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ProviderError {}
