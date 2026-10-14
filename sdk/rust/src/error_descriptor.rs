use crate::ProviderError;
/// Stable package error identity and default summary.
pub struct ErrorDescriptor {
    pub code: &'static str,
    pub key: &'static str,
    pub summary: &'static str,
}
impl ErrorDescriptor {
    pub fn error(&self, detail: Option<&str>) -> ProviderError {
        ProviderError::new(
            self.code,
            self.key,
            detail.map_or_else(
                || self.summary.to_string(),
                |detail| format!("{}: {detail}", self.summary),
            ),
        )
    }
}
