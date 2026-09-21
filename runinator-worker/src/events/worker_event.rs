use super::*;

/// A notable moment in the worker's VM effect/control loops, emitted as it happens.
#[derive(Debug, Clone)]
pub enum WorkerEvent {
    /// A provider effect is about to execute.
    EffectStarted {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        provider: String,
        function: String,
        attempt: i64,
    },
    /// A duplicate delivery was absorbed because that effect is already executing locally.
    EffectSkippedDuplicate { effect_id: Uuid },
    /// A provider effect reached a terminal outcome. `duration_ms` is 0 when it failed before execution
    /// (e.g. secret resolution).
    EffectFinished {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        provider: String,
        function: String,
        outcome: ActionOutcome,
        duration_ms: i64,
        message: Option<String>,
    },
    /// one provider stdout/stderr chunk, already correlated to its durable effect.
    EffectOutputChunk {
        workflow_run_id: Uuid,
        effect_id: Uuid,
        stream: String,
        content: String,
    },
    /// a control command (cancel/pause/resume) was received for a run.
    ControlReceived {
        kind: ControlKind,
        workflow_run_id: Uuid,
    },
}
