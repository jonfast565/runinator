use super::*;

/// A request emitted by the VM. It is converted to an effect record by the durable host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkflowEffectRequest {
    Action {
        provider: String,
        function: String,
        input: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout_seconds: Option<i64>,
        /// The node retry contract is part of the immutable request.  It must not be recovered
        /// from a mutable workflow definition when a delivery is retried after a deploy.
        #[serde(default)]
        retry: WorkflowRetry,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        /// Worker-routing constraints frozen with the request rather than looked up from the
        /// authoring graph by a dispatcher.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        required_labels: BTreeMap<String, String>,
        /// Resolved workspace token retained with the effect receipt and dispatch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace_affinity: Option<Value>,
        /// Stable execution-profile binding selected by the authored action.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        execution_profile: Option<crate::execution_profiles::ExecutionProfileBinding>,
        /// A still-unresolved key expression. The VM host evaluates and records it before the
        /// effect is delivered, so redelivery cannot observe a changed workflow definition.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        idempotency_key: Option<Value>,
        /// Packaged functions are addressed by their immutable binding, not by a provider catalog
        /// lookup that may have changed between compile and delivery.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        function_binding: Option<Box<FunctionBinding>>,
    },
    Timer {
        due_at: i64,
    },
    TimerDelay {
        seconds: i64,
    },
    Approval {
        prompt: Value,
        expires_at: Option<i64>,
    },
    Gate {
        kind: GateKind,
        condition: WorkflowCondition,
        poll_interval_seconds: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deadline_seconds: Option<i64>,
        #[serde(default)]
        continue_on_timeout: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Value::is_null")]
        metadata: Value,
    },
    Signal {
        key: String,
        filter: Option<Value>,
    },
    Input {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
        schema: Value,
    },
    /// Suspend until an event matching this frozen subscription arrives.  This is intentionally
    /// an effect rather than a polling instruction: the coordination host owns the subscription.
    EventWait {
        event_type: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_events: Option<u64>,
    },
    ChildRun {
        workflow_id: Uuid,
        /// Exact immutable target selected by an authored revision pin. Both this and its digest
        /// are carried in the durable effect receipt so a delayed dispatch cannot observe a later
        /// workflow head.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workflow_revision: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workflow_revision_digest: Option<String>,
        input: Value,
        #[serde(default)]
        wait: bool,
        #[serde(default)]
        reuse_open_run: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run_name: Option<Value>,
    },
    /// Wait for existing child or peer workflow runs without creating another one.
    AwaitRun {
        workflow: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run_id: Option<Value>,
        #[serde(default = "default_await_run_mode")]
        mode: String,
    },
    MutexAcquire {
        key: String,
    },
    /// Infrastructure-owned durable effects use a stable kind name and frozen payload. Provider
    /// workers must reject this variant; the engine/web-service coordination host owns it.
    Coordination {
        kind: String,
        input: Value,
    },
}

impl WorkflowEffectRequest {
    pub fn timeline_category(&self) -> WorkflowTimelineCategory {
        match self {
            Self::Action { .. }
            | Self::Timer { .. }
            | Self::TimerDelay { .. }
            | Self::Approval { .. }
            | Self::Gate { .. }
            | Self::Signal { .. }
            | Self::Input { .. }
            | Self::EventWait { .. }
            | Self::ChildRun { .. }
            | Self::AwaitRun { .. }
            | Self::MutexAcquire { .. }
            | Self::Coordination { .. } => WorkflowTimelineCategory::User,
        }
    }
}
