#[allow(unused_imports)]
use super::*;

/// A delayed command consumed by the stateless waker.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WakeCommand {
    /// Settle a suspended VM effect with the carried result.
    Effect {
        due_at: DateTime<Utc>,
        result: EffectResult,
        trace_id: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waker_settings: Option<WakerSettings>,
    },
    /// Deliver a workflow-owned periodic timer interrupt.
    TimerInterrupt {
        due_at: DateTime<Utc>,
        timer: TimerInterruptWake,
        trace_id: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waker_settings: Option<WakerSettings>,
    },
    /// Nudge the engine when a durable orchestration coalescing window closes.
    OrchestrationIntent {
        due_at: DateTime<Utc>,
        wake: OrchestrationIntentWake,
        trace_id: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waker_settings: Option<WakerSettings>,
    },
}

impl WakeCommand {
    pub fn new(due_at: DateTime<Utc>, result: EffectResult, trace_id: Uuid) -> Self {
        Self::Effect {
            due_at,
            result,
            trace_id,
            waker_settings: None,
        }
    }

    pub fn timer_interrupt(
        due_at: DateTime<Utc>,
        workflow_run_id: Uuid,
        timer_id: impl Into<String>,
        interval_seconds: i64,
        trace_id: Uuid,
    ) -> Self {
        Self::TimerInterrupt {
            due_at,
            timer: TimerInterruptWake {
                workflow_run_id,
                timer_id: timer_id.into(),
                interval_seconds,
            },
            trace_id,
            waker_settings: None,
        }
    }

    pub fn orchestration_intent(
        due_at: DateTime<Utc>,
        binding_id: Uuid,
        intent: impl Into<String>,
        trace_id: Uuid,
    ) -> Self {
        Self::OrchestrationIntent {
            due_at,
            wake: OrchestrationIntentWake {
                binding_id,
                intent: intent.into(),
            },
            trace_id,
            waker_settings: None,
        }
    }

    /// Attach the operating policy the receiving broker-only waker should adopt.
    pub fn with_waker_settings(mut self, settings: WakerSettings) -> Self {
        match &mut self {
            Self::Effect { waker_settings, .. }
            | Self::TimerInterrupt { waker_settings, .. }
            | Self::OrchestrationIntent { waker_settings, .. } => {
                *waker_settings = Some(settings);
            }
        }
        self
    }

    pub fn due_at(&self) -> DateTime<Utc> {
        match self {
            Self::Effect { due_at, .. }
            | Self::TimerInterrupt { due_at, .. }
            | Self::OrchestrationIntent { due_at, .. } => *due_at,
        }
    }

    pub fn trace_id(&self) -> Uuid {
        match self {
            Self::Effect { trace_id, .. }
            | Self::TimerInterrupt { trace_id, .. }
            | Self::OrchestrationIntent { trace_id, .. } => *trace_id,
        }
    }

    pub fn waker_settings(&self) -> Option<&WakerSettings> {
        match self {
            Self::Effect { waker_settings, .. }
            | Self::TimerInterrupt { waker_settings, .. }
            | Self::OrchestrationIntent { waker_settings, .. } => waker_settings.as_ref(),
        }
    }

    pub fn effect_result(&self) -> Option<&EffectResult> {
        match self {
            Self::Effect { result, .. } => Some(result),
            Self::TimerInterrupt { .. } | Self::OrchestrationIntent { .. } => None,
        }
    }

    /// Stable identity for broker deduplication while a wake is in flight.
    pub fn dedupe_key(&self) -> String {
        match self {
            Self::Effect { result, .. } => format!("{}:{}", result.effect_id, result.attempt),
            Self::TimerInterrupt { due_at, timer, .. } => format!(
                "timer-interrupt:{}:{}:{}",
                timer.workflow_run_id,
                timer.timer_id,
                due_at.timestamp()
            ),
            Self::OrchestrationIntent { due_at, wake, .. } => format!(
                "orchestration-intent:{}:{}:{}",
                wake.binding_id,
                wake.intent,
                due_at.timestamp_millis()
            ),
        }
    }

    pub fn workflow_run_id(&self) -> Option<Uuid> {
        match self {
            Self::Effect { result, .. } => Some(result.workflow_run_id),
            Self::TimerInterrupt { timer, .. } => Some(timer.workflow_run_id),
            Self::OrchestrationIntent { .. } => None,
        }
    }

    pub fn effect_id(&self) -> Option<Uuid> {
        self.effect_result().map(|result| result.effect_id)
    }
}
