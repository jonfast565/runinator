pub mod discovery;
pub mod errors;
pub mod targeting;
pub mod wire;

pub use targeting::{ActionTarget, ConsumerProfile};
pub use wire::{WireCodec, WireError};

use chrono::{DateTime, Utc};
use runinator_models::{
    providers::ProviderMetadata,
    replicas::ReplicaRegistrationRequest,
    runs::{ProviderTerminalControl, TerminalInteraction},
    server_settings::WakerSettings,
    value::Value,
    workflow_vm::{
        UnsupportedWorkflowVmVersion, WORKFLOW_EFFECT_PROTOCOL_VERSION, WorkflowEffectRequest,
        WorkflowEffectStatus, ensure_effect_protocol_version,
    },
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod gossip_message;
pub use self::gossip_message::GossipMessage;

mod effect_executor;
pub use self::effect_executor::EffectExecutor;

mod effect_result_kind;
pub use self::effect_result_kind::EffectResultKind;

#[cfg(test)]
mod effect_protocol_tests {
    use super::*;
    use runinator_models::workflow_vm::WorkflowEffectRequest;

    #[test]
    fn status_result_preserves_effect_and_continuation_correlation() {
        let command = EffectCommand {
            version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            command_id: Uuid::now_v7(),
            effect_id: Uuid::now_v7(),
            workflow_run_id: Uuid::now_v7(),
            continuation_id: Uuid::now_v7(),
            attempt: 3,
            request: WorkflowEffectRequest::Timer { due_at: 1 },
            executor: EffectExecutor::Infrastructure,
            target: ActionTarget::Any,
            trace_id: Uuid::now_v7(),
            trace_context: std::collections::HashMap::new(),
            idempotency_key: "effect-key".into(),
            notification_delivery_id: None,
        };
        let result = EffectResult::status(
            &command,
            WorkflowEffectStatus::Succeeded,
            Some(Value::String("ok".into())),
            None,
        );
        assert_eq!(result.effect_id, command.effect_id);
        assert_eq!(result.continuation_id, command.continuation_id);
        assert_eq!(result.attempt, command.attempt);
        assert!(command.is_supported());
        assert!(result.is_supported());
    }

    #[test]
    fn incompatible_effect_protocol_is_rejected_before_handling() {
        let raw = format!(
            r#"{{"version":{},"command_id":"00000000-0000-0000-0000-000000000000","effect_id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","continuation_id":"00000000-0000-0000-0000-000000000000","attempt":0,"request":{{"type":"timer","due_at":1}},"executor":"infrastructure","target":{{"kind":"any"}},"trace_id":"00000000-0000-0000-0000-000000000000","trace_context":{{}},"idempotency_key":"x"}}"#,
            WORKFLOW_EFFECT_PROTOCOL_VERSION + 1
        );
        let command: EffectCommand = serde_json::from_str(&raw).unwrap();
        assert!(!command.is_supported());
        assert_eq!(
            command.ensure_supported().unwrap_err().actual,
            WORKFLOW_EFFECT_PROTOCOL_VERSION + 1
        );
    }

    #[test]
    fn effect_command_has_a_pinned_json_shape() {
        let command = EffectCommand {
            version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            command_id: Uuid::nil(),
            effect_id: Uuid::nil(),
            workflow_run_id: Uuid::nil(),
            continuation_id: Uuid::nil(),
            attempt: 0,
            request: WorkflowEffectRequest::Timer { due_at: 1 },
            executor: EffectExecutor::Infrastructure,
            target: ActionTarget::Any,
            trace_id: Uuid::nil(),
            trace_context: std::collections::HashMap::new(),
            idempotency_key: "key".into(),
            notification_delivery_id: None,
        };
        assert_eq!(
            serde_json::to_string(&command).unwrap(),
            r#"{"version":1,"command_id":"00000000-0000-0000-0000-000000000000","effect_id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","continuation_id":"00000000-0000-0000-0000-000000000000","attempt":0,"request":{"type":"timer","due_at":1},"executor":"infrastructure","target":{"kind":"any"},"trace_id":"00000000-0000-0000-0000-000000000000","trace_context":{},"idempotency_key":"key"}"#
        );
    }
}

mod control_kind;
pub use self::control_kind::ControlKind;

mod agent_directive_kind;
pub use self::agent_directive_kind::AgentDirectiveKind;

mod agent_directive_status;
pub use self::agent_directive_status::AgentDirectiveStatus;

mod agent_directive_state;
pub use self::agent_directive_state::AgentDirectiveState;

mod replica_availability;
pub use self::replica_availability::ReplicaAvailability;

mod ws_ingress_command;
pub use self::ws_ingress_command::WsIngressCommand;

/// The canonical VM debugger operations against a run. One tagged contract keeps the frontend,
/// web service, and future broker paths aligned.
/// which thread of control a debug verb addresses.
///
/// `None` means "the one the operator is looking at" — the first parked cursor, else the primary.
/// every verb that acts on a position carries this, because a run with fan-out has several and
/// stepping the wrong one is not a recoverable mistake. omitting it keeps single-cursor clients
/// working unchanged: the field is absent from the wire in that case.
pub type CursorTarget = Option<Uuid>;

mod debug_verb;
pub use self::debug_verb::DebugVerb;

mod ui_event_kind;
pub use self::ui_event_kind::UiEventKind;

#[cfg(test)]
mod tests;

mod worker_peer;
pub use worker_peer::WorkerPeer;

mod worker_announcement;
pub use worker_announcement::WorkerAnnouncement;

mod web_service_announcement;
pub use web_service_announcement::WebServiceAnnouncement;

mod effect_command;
pub use effect_command::EffectCommand;

mod effect_dispatch_record;
pub use effect_dispatch_record::EffectDispatchRecord;

mod notification_effect_dispatch_record;
pub use notification_effect_dispatch_record::NotificationEffectDispatchRecord;

mod effect_result;
pub use effect_result::EffectResult;

mod control_command;
pub use control_command::{ControlAction, ControlCommand};

mod agent_command;
pub use agent_command::AgentCommand;

mod agent_directive_result;
pub use agent_directive_result::AgentDirectiveResult;

mod agent_directive_record;
pub use agent_directive_record::AgentDirectiveRecord;

mod wake_command;
pub use wake_command::WakeCommand;

mod timer_interrupt_wake;
pub use timer_interrupt_wake::TimerInterruptWake;

mod orchestration_intent_wake;
pub use orchestration_intent_wake::OrchestrationIntentWake;

mod debug_command;
pub use debug_command::DebugCommand;

mod ui_event;
pub use ui_event::UiEvent;
