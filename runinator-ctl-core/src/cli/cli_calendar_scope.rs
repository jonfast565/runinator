use super::*;

#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum CliCalendarScope {
    #[default]
    User,
    Organization,
    Platform,
}

impl CliCalendarScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Organization => "organization",
            Self::Platform => "platform",
        }
    }
}
