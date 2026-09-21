use super::*;

/// CLI-facing setting kind, mapped to the shared `SettingKind`.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum CliSettingKind {
    #[default]
    Secret,
    Config,
}

impl From<CliSettingKind> for SettingKind {
    fn from(kind: CliSettingKind) -> Self {
        match kind {
            CliSettingKind::Secret => SettingKind::Secret,
            CliSettingKind::Config => SettingKind::Config,
        }
    }
}
