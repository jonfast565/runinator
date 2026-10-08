/// Transport-independent failure classification for execution capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityErrorKind {
    Timeout,
    Unavailable,
    Rejected,
    InvalidResponse,
}
