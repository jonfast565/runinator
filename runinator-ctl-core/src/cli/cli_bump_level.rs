use super::*;

/// CLI-facing semantic-version bump level, mapped to the shared `SemVerBump`.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum CliBumpLevel {
    Major,
    #[default]
    Minor,
    Patch,
}

impl From<CliBumpLevel> for SemVerBump {
    fn from(level: CliBumpLevel) -> Self {
        match level {
            CliBumpLevel::Major => SemVerBump::Major,
            CliBumpLevel::Minor => SemVerBump::Minor,
            CliBumpLevel::Patch => SemVerBump::Patch,
        }
    }
}
