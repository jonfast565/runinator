use super::*;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliInspectionMode {
    Disabled,
    Paused,
    Review,
}

impl CliInspectionMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Paused => "paused",
            Self::Review => "review",
        }
    }
}
