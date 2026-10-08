//! Generic correlated-orchestration admission and deterministic intent reduction.

use std::sync::Arc;

use chrono::{Duration, Utc};
use runinator_models::orchestration::AdapterDefinition;
use runinator_models::orchestration::ControlEffect;
use runinator_models::orchestration::EpochStopAction;
use runinator_models::orchestration::ExternalOperation;
use runinator_models::orchestration::IngressAdmission;
use runinator_models::orchestration::IngressEvent;
use runinator_models::orchestration::IngressEventDisposition;
use runinator_models::orchestration::IngressEventRecord;
use runinator_models::orchestration::IngressInboxEntry;
use runinator_models::orchestration::IngressLifecycle;
use runinator_models::orchestration::IngressPolicy;
use runinator_models::orchestration::NewOrchestrationBinding;
use runinator_models::orchestration::OrchestrationBinding;
use runinator_models::orchestration::OrchestrationCommand;
use runinator_models::orchestration::OrchestrationCorrelationAlias;
use runinator_models::orchestration::OrchestrationEpoch;
use runinator_models::orchestration::OrchestrationEventReduction;
use runinator_models::orchestration::OrchestrationEvidence;
use runinator_models::orchestration::OrchestrationPendingIntent;
use runinator_models::orchestration::OrchestrationPolicy;
use runinator_models::orchestration::OrchestrationStatus;
use runinator_models::orchestration::RestartSelector;
use runinator_models::orchestration::WorkspaceRecovery;
use runinator_models::orchestration::validate_correlation_alias_identity;
use runinator_models::pipelines::Pipeline;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{
        DefinitionStore, ExternalOperationUpdate, IngressStore, NewOrchestrationCommand,
        NewOrchestrationCorrelationAlias, NewOrchestrationEpoch, OrchestrationBindingFilter,
        OrchestrationBindingUpdate, OrchestrationStore, WorkflowVmStore, WorkspaceStore,
    },
};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IntentApplyOutcome {
    Applied,
    IgnoredState,
    IgnoredSubjectRevision,
    IgnoredNoActiveMember,
}

impl IntentApplyOutcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::IgnoredState => "ignored_state",
            Self::IgnoredSubjectRevision => "ignored_subject_revision",
            Self::IgnoredNoActiveMember => "ignored_no_active_member",
        }
    }
}

/// Resolve named-intent precedence without knowing any provider or problem-domain vocabulary.
pub fn choose_intent<'a>(
    candidates: impl IntoIterator<Item = &'a str>,
    policy: &OrchestrationPolicy,
) -> IntentDecision {
    let mut matched = candidates
        .into_iter()
        .filter(|name| policy.intents.contains_key(*name))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    matched.sort();
    matched.dedup();
    matched.sort_by(|left, right| {
        policy.intents[right]
            .priority
            .cmp(&policy.intents[left].priority)
            .then_with(|| left.cmp(right))
    });
    let winner = matched.first().cloned();
    let suppressed = matched.iter().skip(1).cloned().collect();
    IntentDecision {
        matched,
        winner,
        suppressed,
    }
}

fn is_active_harnessed_ai_effect(effect: &runinator_models::workflow_vm::WorkflowEffect) -> bool {
    if !matches!(
        effect.status,
        runinator_models::workflow_vm::WorkflowEffectStatus::Running
            | runinator_models::workflow_vm::WorkflowEffectStatus::InputRequired
    ) {
        return false;
    }
    matches!(
        &effect.request,
        runinator_models::workflow_vm::WorkflowEffectRequest::Action {
            provider,
            function,
            input,
            ..
        } if provider == "ai-command"
            && matches!(function.as_str(), "claude_code" | "codex" | "copilot")
            && input.get("harnessed").and_then(Value::as_bool) == Some(true)
    )
}

fn resolve_restart_member(
    binding: &OrchestrationBinding,
    selector: &RestartSelector,
) -> Option<String> {
    match selector {
        RestartSelector::Entry => binding.policy.entry_member.clone(),
        RestartSelector::Current => binding.current_phase.clone(),
        RestartSelector::Member(member) => Some(member.clone()),
    }
}

fn signal_revision_matches(expected: Option<&str>, payload: &Value, pointer: &str) -> bool {
    expected
        .is_some_and(|expected| payload.pointer(pointer).and_then(Value::as_str) == Some(expected))
}

#[cfg(test)]
#[path = "orchestration_operations_tests.rs"]
mod tests;

mod intent_decision;
pub use intent_decision::IntentDecision;

mod orchestration_operations;
pub use orchestration_operations::OrchestrationOperations;

mod out_of_band_override_request;
pub use out_of_band_override_request::OutOfBandOverrideRequest;
