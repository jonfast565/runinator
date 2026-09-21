use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProviderExecutionEvent {
    Chunk {
        stream: String,
        content: String,
    },
    Artifact {
        name: String,
        mime_type: String,
        size_bytes: i64,
        uri: String,
        #[serde(default)]
        metadata: Value,
    },
    Message {
        message: String,
    },
    /// Normalized accounting metadata retained by the worker and attached to the terminal result.
    /// It is never exposed as workflow output.
    AiUsage {
        usage: crate::ai_usage::AiUsage,
    },
    /// A structured, non-terminal provider event. This keeps long-lived agent and other
    /// streaming providers observable without treating provider-specific payloads as workflow
    /// completion output.
    Progress {
        kind: String,
        #[serde(default)]
        payload: Value,
    },
    TerminalInteraction {
        interaction: TerminalInteraction,
    },
}
