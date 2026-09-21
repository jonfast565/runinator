use super::*;

/// CLI-facing REXRAP typing policy.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum CliTyping {
    #[default]
    Strict,
    Permissive,
}

impl From<CliTyping> for TypePolicy {
    fn from(policy: CliTyping) -> Self {
        match policy {
            CliTyping::Strict => TypePolicy::Strict,
            CliTyping::Permissive => TypePolicy::Permissive,
        }
    }
}

impl CliTyping {
    pub fn label(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Permissive => "permissive",
        }
    }
}
