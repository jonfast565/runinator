use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum DebugVerb {
    /// Advance exactly one VM boundary, then pause again.
    Step {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cursor: CursorTarget,
    },
    /// resume normal execution.
    Continue {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cursor: CursorTarget,
    },
    /// Resume one parked branch until it reaches `node_id` or an ordinary breakpoint first.
    RunTo { cursor: Uuid, node_id: String },
    /// Replace the run-scoped breakpoint set used by every continuation.
    SetBreakpoints { breakpoints: Vec<String> },
    /// Pause each branch once, before its next failure is routed.
    SetPauseOnFailure { enabled: bool },
}

impl runinator_platform::validation::Validate for DebugVerb {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        Ok(())
    }
}
