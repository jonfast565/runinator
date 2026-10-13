use serde::{Deserialize, Serialize};

/// where a code package executes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageExecutionMode {
    Host,
    #[default]
    Container,
}
