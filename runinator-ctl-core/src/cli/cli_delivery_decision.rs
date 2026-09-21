use super::*;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliDeliveryDecision {
    Approve,
    Retry,
    Drop,
}

impl CliDeliveryDecision {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Retry => "retry",
            Self::Drop => "drop",
        }
    }
}
