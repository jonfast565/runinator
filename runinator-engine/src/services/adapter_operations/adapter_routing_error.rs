#[derive(Debug)]
pub enum AdapterRoutingError {
    Rejected(String),
    Unavailable(String),
}

impl From<&str> for AdapterRoutingError {
    fn from(value: &str) -> Self {
        Self::Rejected(value.into())
    }
}

impl std::fmt::Display for AdapterRoutingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (descriptor, detail) = match self {
            Self::Rejected(detail) => (crate::errors::ADAPTER_EVENT_REJECTED, detail),
            Self::Unavailable(detail) => (crate::errors::ADAPTER_EVENT_UNAVAILABLE, detail),
        };
        write!(f, "{} - {}: {detail}", descriptor.code, descriptor.summary)
    }
}

impl std::error::Error for AdapterRoutingError {}
