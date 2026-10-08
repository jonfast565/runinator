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
#[path = "lib_tests.rs"]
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
