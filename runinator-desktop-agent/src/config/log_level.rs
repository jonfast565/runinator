use super::*;

/// verbosity for the agent's tracing output, surfaced live in the in-app log console. maps to a
/// tracing `EnvFilter` base level (see `crate::logging`); the GUI dropdown drives it at runtime.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    /// levels in increasing-verbosity order, for the GUI dropdown.
    pub const ALL: [LogLevel; 5] = [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ];

    /// parse a CLI/env spelling; `None` when unrecognized so a caller can keep the persisted value.
    pub fn parse(raw: &str) -> Option<Self> {
        LogLevel::ALL
            .into_iter()
            .find(|level| level.as_str() == raw.trim().to_ascii_lowercase())
    }

    /// the lowercase name, both the serde form and the tracing filter directive.
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
            LogLevel::Trace => "trace",
        }
    }
}
