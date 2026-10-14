use serde::{Deserialize, Serialize};

use super::PackageExecutionMode;

/// server-owned execution boundary; missing policy never permits host execution.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageExecutionPolicy {
    AllowHost,
    #[default]
    ContainerOnly,
}

impl PackageExecutionPolicy {
    pub const fn effective_mode(self, requested: PackageExecutionMode) -> PackageExecutionMode {
        match self {
            Self::AllowHost => requested,
            Self::ContainerOnly => PackageExecutionMode::Container,
        }
    }
}
