use super::*;

/// Input sent by an operator to a provider-owned terminal session. The worker routes these
/// messages to the exact in-flight effect; providers that do not expose a terminal simply never
/// take the receiver from their event sink.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProviderTerminalControl {
    Input { data: String },
    Resize { cols: u16, rows: u16 },
    Eof,
}

impl runinator_platform::validation::Validate for ProviderTerminalControl {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        match self {
            Self::Input { data } if data.len() > 65_536 => {
                Err(runinator_platform::validation::ValidationError::new(
                    "data",
                    "terminal input chunks may not exceed 64 KiB",
                ))
            }
            Self::Resize { cols: 0, .. } => {
                Err(runinator_platform::validation::ValidationError::new(
                    "cols",
                    "must be greater than zero",
                ))
            }
            Self::Resize { rows: 0, .. } => {
                Err(runinator_platform::validation::ValidationError::new(
                    "rows",
                    "must be greater than zero",
                ))
            }
            _ => Ok(()),
        }
    }
}
