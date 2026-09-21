use super::*;

/// the outcome of a yielded call, handed back to the vm to resume with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InvocationEffectResult {
    /// the call produced a value.
    Ok { value: Value },
    /// the call failed after exhausting its own retry policy.
    Failed { message: String },
}

impl InvocationEffectResult {
    pub fn ok(value: Value) -> Self {
        Self::Ok { value }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
        }
    }
}
