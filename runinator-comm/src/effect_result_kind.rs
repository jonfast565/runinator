use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EffectResultKind {
    Status {
        status: WorkflowEffectStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Chunk {
        stream: String,
        content: String,
    },
    Artifact {
        artifact: Value,
    },
    Progress {
        kind: String,
        #[serde(default)]
        payload: Value,
    },
    TerminalInteraction {
        interaction: TerminalInteraction,
    },
    /// The executing host has taken this attempt. It carries the executor's replica id, which is
    /// the VM's executor lease — the fact replica load and stale-replica reaping read now that
    /// node runs are gone. It is advisory: an effect settles whether or not a claim arrived.
    Claimed {
        executor_replica_id: Uuid,
    },
}
