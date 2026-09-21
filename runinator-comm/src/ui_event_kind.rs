use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiEventKind {
    WorkflowsChanged,
    ExecutionProfilesChanged,
    WorkflowRunChanged {
        run_id: Uuid,
    },
    WorkflowRunActivity,
    PipelineRunChanged {
        run_id: Uuid,
    },
    PipelineRunActivity,
    OrchestrationChanged {
        orchestration_id: Uuid,
    },
    AdapterChanged {
        adapter_id: Uuid,
    },
    ExternalOperationChanged {
        operation_id: Uuid,
        orchestration_id: Uuid,
    },
    NotificationCreated {
        notification_id: Uuid,
    },
    NotificationsChanged,
    ReplicasChanged,
    /// a freeze window was created, edited, or removed, so what is currently suspended changed.
    SchedulesChanged,
    IngressControlChanged {
        stream: String,
        record_id: Uuid,
        state: String,
        owner_scope: runinator_models::rbac::ScopeRef,
    },
}
