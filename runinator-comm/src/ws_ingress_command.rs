use super::*;

/// A message addressed to the engine from a non-web-service runtime, carried on the ingress
/// channel. The engine is the sole consumer, so producers never depend on each other.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsIngressCommand {
    /// waker -> engine: a timer wake came due; settle its effect with the carried result.
    SettleEffect {
        result: EffectResult,
        /// carried over from the originating wake.
        trace_id: Uuid,
    },
    /// waker -> engine: a workflow-owned periodic timer elapsed. The engine records the pending
    /// interrupt and advances this declaration's durable schedule atomically.
    TimerInterrupt {
        timer: TimerInterruptWake,
        due_at: DateTime<Utc>,
        trace_id: Uuid,
    },
    /// waker -> engine: a durable coalescing deadline arrived. The reducer reloads pending state
    /// and decides whether this wake is current, superseded, or already consumed.
    OrchestrationIntent {
        wake: OrchestrationIntentWake,
        due_at: DateTime<Utc>,
        trace_id: Uuid,
    },
    /// worker -> WS: a control request from an executing action.
    Control {
        workflow_run_id: Uuid,
        kind: ControlKind,
    },
    /// agent -> WS: completion or refusal of a durable fleet command.
    AgentDirectiveResult { result: AgentDirectiveResult },
    /// non-web-service runtime -> engine: durable lifecycle observation. This is intentionally
    /// broker mediated so data-plane runtimes do not need to call the web service to appear in the
    /// fleet.
    ReplicaAvailability { availability: ReplicaAvailability },
}

impl WsIngressCommand {
    pub fn settle_effect(result: EffectResult, trace_id: Uuid) -> Self {
        Self::SettleEffect { result, trace_id }
    }

    pub fn timer_interrupt(
        timer: TimerInterruptWake,
        due_at: DateTime<Utc>,
        trace_id: Uuid,
    ) -> Self {
        Self::TimerInterrupt {
            timer,
            due_at,
            trace_id,
        }
    }

    pub fn orchestration_intent(
        wake: OrchestrationIntentWake,
        due_at: DateTime<Utc>,
        trace_id: Uuid,
    ) -> Self {
        Self::OrchestrationIntent {
            wake,
            due_at,
            trace_id,
        }
    }

    pub fn control(workflow_run_id: Uuid, kind: ControlKind) -> Self {
        Self::Control {
            workflow_run_id,
            kind,
        }
    }

    pub fn replica_available(
        registration: ReplicaRegistrationRequest,
        providers: Vec<ProviderMetadata>,
    ) -> Self {
        Self::ReplicaAvailability {
            availability: ReplicaAvailability::Available {
                registration,
                providers,
            },
        }
    }

    pub fn replica_offline(replica_id: Uuid, runtime_id: impl Into<String>) -> Self {
        Self::ReplicaAvailability {
            availability: ReplicaAvailability::Offline {
                replica_id,
                runtime_id: runtime_id.into(),
            },
        }
    }

    /// stable identity for broker deduplication while a message is in flight.
    pub fn dedupe_key(&self) -> String {
        match self {
            Self::SettleEffect { result, .. } => {
                format!("settle:{}:{}", result.effect_id, result.attempt)
            }
            Self::TimerInterrupt { timer, due_at, .. } => format!(
                "timer-interrupt:{}:{}:{}",
                timer.workflow_run_id,
                timer.timer_id,
                due_at.timestamp()
            ),
            Self::OrchestrationIntent { wake, due_at, .. } => format!(
                "orchestration-intent:{}:{}:{}",
                wake.binding_id,
                wake.intent,
                due_at.timestamp_millis()
            ),
            Self::Control {
                workflow_run_id,
                kind,
            } => format!("control:{workflow_run_id}:{kind:?}"),
            Self::AgentDirectiveResult { result } => {
                format!(
                    "agent-directive-result:{}:{:?}",
                    result.directive_id, result.status
                )
            }
            Self::ReplicaAvailability { availability } => match availability {
                ReplicaAvailability::Available { registration, .. } => {
                    format!(
                        "replica-available:{}:{}",
                        registration.replica_id.unwrap_or_default(),
                        registration.runtime_id
                    )
                }
                ReplicaAvailability::Offline {
                    replica_id,
                    runtime_id,
                } => format!("replica-offline:{replica_id}:{runtime_id}"),
            },
        }
    }
}
