//! reconciling an authored definition with what the running operating profile can actually offer.

use runinator_models::{operating_profile::OperatingProfile, workflows::WorkflowDefinition};

/// Drop execution-profile bindings the personal operating profile cannot honour.
///
/// Personal has no execution-profile capability at all, so a binding authored against one is not a
/// credential here, it is a dangling reference: it would pass authoring and then fail at dispatch
/// when the worker tried to resolve it. Dropping it leaves the action authenticating from the
/// machine it runs on, which in an embedded deployment is the operator's own `gh`/`claude` login
/// and is the credential the profile would have carried anyway.
///
/// This is deliberately a normalization rather than a rejection, so one pack can target a cluster
/// and a personal deployment without being rewritten for each. Returns how many bindings were
/// dropped so callers can report it.
pub fn strip_unsupported_execution_profiles(
    profile: OperatingProfile,
    workflow: &mut WorkflowDefinition,
) -> usize {
    if profile.supports(runinator_models::operating_profile::RuntimeCapability::ExecutionProfiles) {
        return 0;
    }
    let mut dropped = 0;
    for node in &mut workflow.definition.nodes {
        for action in [node.action.as_mut(), node.compensation.as_mut()]
            .into_iter()
            .flatten()
        {
            if action.execution_profile.take().is_some() {
                dropped += 1;
            }
        }
    }
    dropped
}

#[cfg(test)]
#[path = "profile_normalization_tests.rs"]
mod tests;
