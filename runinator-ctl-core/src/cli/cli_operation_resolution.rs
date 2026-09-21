use super::*;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliOperationResolution {
    Succeeded,
    Failed,
    Retry,
}

impl CliOperationResolution {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Retry => "retry",
        }
    }
}
