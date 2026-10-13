use serde::{Deserialize, Serialize};

/// Latest observation of one worker-local preparation environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackagePreparationState {
    Preparing,
    Ready,
    Failed,
    Canceled,
    Evicted,
}
