use std::collections::BTreeMap;

use crate::{types::RuninatorType, value::Value};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::identifier;
use runinator_platform::validation::required_text;

mod ingress_lifecycle;
pub use self::ingress_lifecycle::IngressLifecycle;

mod ingress_action;
pub use self::ingress_action::IngressAction;

mod ingress_predicate_operator;
pub use self::ingress_predicate_operator::IngressPredicateOperator;

mod orchestration_status;
pub use self::orchestration_status::OrchestrationStatus;

mod control_effect;
pub use self::control_effect::ControlEffect;

mod restart_selector;
pub use self::restart_selector::RestartSelector;

mod epoch_stop_action;
pub use self::epoch_stop_action::EpochStopAction;

fn default_workspace_lease_seconds() -> u64 {
    300
}

mod workspace_recovery;
pub use self::workspace_recovery::WorkspaceRecovery;

mod budget_exhaustion;
pub use self::budget_exhaustion::BudgetExhaustion;

fn validate_json_pointer(pointer: &str) -> Result<(), String> {
    if pointer.is_empty() || pointer.starts_with('/') {
        Ok(())
    } else {
        Err(format!("'{pointer}' is not a JSON pointer"))
    }
}

mod orchestration_command_status;
pub use self::orchestration_command_status::OrchestrationCommandStatus;

mod delivery_semantics;
pub use self::delivery_semantics::DeliverySemantics;

mod external_operation_status;
pub use self::external_operation_status::ExternalOperationStatus;

mod adapter_authentication_kind;
pub use self::adapter_authentication_kind::AdapterAuthenticationKind;

mod adapter_authentication;
pub use self::adapter_authentication::AdapterAuthentication;

mod adapter_transport;
pub use self::adapter_transport::AdapterTransport;

/// The narrowest identity widths every database backend can store. `scope` and `correlation_key`
/// both sit inside one exact unique key, which mysql caps at 3072 utf8mb4 bytes, so they are far
/// smaller than the payload limits around them. Keep these in step with the column widths in
/// `migrations/*/20260827000002_ingress_admissions.sql`.
pub const INGRESS_SOURCE_LIMIT: usize = 128;
pub const INGRESS_DELIVERY_ID_LIMIT: usize = 512;
pub const INGRESS_EVENT_TYPE_LIMIT: usize = 256;
pub const INGRESS_SCOPE_LIMIT: usize = 255;
pub const INGRESS_CORRELATION_KEY_LIMIT: usize = 255;

/// Validate an alternate correlation identity against the narrowest storage contract supported by
/// every database backend. Alias identities are intentionally smaller than arbitrary normalized
/// event identities because all three values participate in one unique lookup key.
pub fn validate_correlation_alias_identity(
    source: &str,
    scope: &str,
    correlation_key: &str,
) -> Result<(), String> {
    for (name, value, limit) in [
        ("source", source, 128usize),
        ("scope", scope, 255usize),
        ("correlation_key", correlation_key, 255usize),
    ] {
        if value.trim().is_empty() {
            return Err(format!("correlation alias {name} must not be empty"));
        }
        if value.len() > limit || value.chars().any(char::is_control) {
            return Err(format!("correlation alias {name} is not a valid identity"));
        }
    }
    Ok(())
}

mod ingress_target_kind;
pub use self::ingress_target_kind::IngressTargetKind;

mod ingress_admission_status;
pub use self::ingress_admission_status::IngressAdmissionStatus;

mod ingress_admission_claim;
pub use self::ingress_admission_claim::IngressAdmissionClaim;

mod ingress_event_disposition;
pub use self::ingress_event_disposition::IngressEventDisposition;

mod ingress_queue_state;
pub use self::ingress_queue_state::IngressQueueState;

#[cfg(test)]
mod ingress_policy_tests {
    use super::*;

    #[test]
    fn rejects_invalid_lifecycle_action_pairs() {
        let policy = IngressPolicy {
            scope: "issue.lifecycle".into(),
            routes: vec![IngressRoute {
                event_type: "changed".into(),
                lifecycle: IngressLifecycle::Unbound,
                action: IngressAction::Interrupt,
                predicates: vec![],
                intent: None,
            }],
            setting_bindings: vec![],
        };
        assert!(policy.validate().is_err());
    }

    #[test]
    fn orchestration_entry_must_be_a_declared_member_and_epoch_budget_is_positive() {
        let policy = OrchestrationPolicy {
            entry_member: Some("acme.mission.implement".into()),
            max_epochs: Some(3),
            ..Default::default()
        };
        assert!(policy.validate(["acme.mission.implement"]).is_ok());
        assert!(policy.validate(["acme.mission.review"]).is_err());

        let zero_budget = OrchestrationPolicy {
            max_epochs: Some(0),
            ..Default::default()
        };
        assert!(zero_budget.validate(["acme.mission.implement"]).is_err());
    }

    #[test]
    fn concrete_event_actions_honor_route_predicates() {
        let policy = IngressPolicy {
            scope: "items".into(),
            routes: vec![IngressRoute {
                event_type: "changed".into(),
                lifecycle: IngressLifecycle::Unbound,
                action: IngressAction::Start,
                predicates: vec![IngressPredicate {
                    pointer: "/labels".into(),
                    operator: IngressPredicateOperator::Contains,
                    value: Some(Value::String("auto".into())),
                    resolved_value: None,
                }],
                intent: None,
            }],
            setting_bindings: vec![],
        };
        assert_eq!(
            policy.action_for_payload(
                "changed",
                IngressLifecycle::Unbound,
                &crate::json!({ "labels": ["auto"] }),
            ),
            Some(IngressAction::Start)
        );
        assert_eq!(
            policy.action_for_payload(
                "changed",
                IngressLifecycle::Unbound,
                &crate::json!({ "labels": ["manual"] }),
            ),
            None
        );
    }

    #[test]
    fn dispatch_routes_require_a_matching_orchestration_intent() {
        let policy = IngressPolicy {
            scope: "items".into(),
            routes: vec![IngressRoute {
                event_type: "changed".into(),
                lifecycle: IngressLifecycle::Active,
                action: IngressAction::Dispatch,
                predicates: vec![],
                intent: Some("refresh".into()),
            }],
            setting_bindings: vec![],
        };
        assert!(policy.validate_dispatches(None).is_err());

        let mut orchestration = OrchestrationPolicy::default();
        orchestration.intents.insert(
            "refresh".into(),
            IntentPolicy {
                effect: ControlEffect::Observe,
                priority: 10,
                coalesce_seconds: None,
                stop: EpochStopAction::Cancel,
                restart: RestartSelector::Entry,
                subject_revision_pointer: None,
                allow_self_originated: false,
                signal_name: None,
            },
        );
        assert!(policy.validate_dispatches(Some(&orchestration)).is_ok());

        orchestration.intents.clear();
        assert!(policy.validate_dispatches(Some(&orchestration)).is_err());
    }

    fn kind(kind: &str, scope_template: Option<&str>) -> AdapterKindMetadata {
        AdapterKindMetadata {
            kind: kind.into(),
            version: "1".into(),
            display_name: kind.into(),
            description: None,
            fields: vec![],
            polling_fields: vec![],
            event_names: vec![],
            canonical_pointers: vec![],
            capabilities: vec![],
            polling_authentication: vec![],
            polling_secret_fields: vec![],
            execution_profile_scopes: vec![],
            execution_profile_required_labels: Default::default(),
            identity_fields: vec![],
            scope_template: scope_template.map(str::to_owned),
            setup_instructions: vec![],
        }
    }

    fn scoped(scope: &str) -> IngressPolicy {
        IngressPolicy {
            scope: scope.into(),
            routes: vec![],
            setting_bindings: vec![],
        }
    }

    #[test]
    fn an_ingress_scope_no_adapter_can_emit_is_refused() {
        // the three cases that cost the harness bring-up a day: a mission-shaped scope against a
        // kind that only ever emits repository scopes, the repository scope that does reach, and a
        // kind whose whole scope is a placeholder and therefore reaches anything.
        let github = kind("github", Some("github:repository:{repository_id}"));
        let error = scoped("mission.flint.review")
            .validate_reachability(&[github.clone()])
            .expect_err("a mission scope is not a repository scope");
        assert!(error.contains("mission.flint.review"), "{error}");
        assert!(error.contains("github:repository:"), "{error}");

        assert!(
            scoped("github:repository:1242743236")
                .validate_reachability(&[github.clone()])
                .is_ok()
        );
        // the placeholder has to consume something: the bare prefix names no repository.
        assert!(
            scoped("github:repository:")
                .validate_reachability(&[github.clone()])
                .is_err()
        );
        assert!(
            scoped("mission.flint.review")
                .validate_reachability(&[github, kind("jira", Some("{routing_scope}"))])
                .is_ok()
        );
    }

    #[test]
    fn a_kind_that_declares_no_scope_template_never_blocks_an_apply() {
        // reachability is a guard, not a gate: a kind that has not described its scope says
        // nothing about what is reachable, and must not turn an apply into a refusal.
        assert!(
            scoped("anything at all")
                .validate_reachability(&[kind("generic_webhook", None)])
                .is_ok()
        );
        assert!(scoped("anything at all").validate_reachability(&[]).is_ok());
    }

    #[test]
    fn correlation_alias_identity_matches_the_cross_database_key_limits() {
        assert!(validate_correlation_alias_identity("github", "issues", "owner/repo#42").is_ok());
        assert!(validate_correlation_alias_identity("github", "issues", "\n").is_err());
        assert!(validate_correlation_alias_identity("github", "issues", &"x".repeat(256)).is_err());
    }
}

mod gate_kind;
pub use self::gate_kind::GateKind;

/// scope every action-node idempotency key is stored under, keeping the reserved keys the platform
/// manages separate from the caller-chosen scopes of the manual put/get store. the workflow
/// qualification lives inside the key itself, stamped by the reducer.
pub const ACTION_IDEMPOTENCY_SCOPE: &str = "action";

mod idempotency_claim;
pub use self::idempotency_claim::IdempotencyClaim;

fn default_idempotency_lease_seconds() -> i64 {
    60
}

mod ingress_predicate;
pub use ingress_predicate::IngressPredicate;

mod ingress_route;
pub use ingress_route::IngressRoute;

mod ingress_policy;
pub use ingress_policy::IngressPolicy;

mod intent_policy;
pub use intent_policy::IntentPolicy;

mod result_mapping;
pub use result_mapping::ResultMapping;

mod workspace_policy;
pub use workspace_policy::WorkspacePolicy;

mod phase_policy;
pub use phase_policy::PhasePolicy;

mod budget_policy;
pub use budget_policy::BudgetPolicy;

mod orchestration_policy;
pub use orchestration_policy::OrchestrationPolicy;

mod orchestration_correlation_alias;
pub use orchestration_correlation_alias::OrchestrationCorrelationAlias;

mod orchestration_binding;
pub use orchestration_binding::OrchestrationBinding;

mod new_orchestration_binding;
pub use new_orchestration_binding::NewOrchestrationBinding;

mod orchestration_epoch;
pub use orchestration_epoch::OrchestrationEpoch;

mod orchestration_event_reduction;
pub use orchestration_event_reduction::OrchestrationEventReduction;

mod orchestration_pending_intent;
pub use orchestration_pending_intent::OrchestrationPendingIntent;

mod orchestration_command;
pub use orchestration_command::OrchestrationCommand;

mod orchestration_evidence;
pub use orchestration_evidence::OrchestrationEvidence;

mod external_operation;
pub use external_operation::ExternalOperation;

mod adapter_configuration_field;
pub use adapter_configuration_field::AdapterConfigurationField;

mod adapter_kind_metadata;
pub use adapter_kind_metadata::AdapterKindMetadata;

mod adapter_kind_catalog_entry;
pub use adapter_kind_catalog_entry::AdapterKindCatalogEntry;

mod adapter_definition;
pub use adapter_definition::AdapterDefinition;

mod adapter_revision;
pub use adapter_revision::AdapterRevision;

mod adapter_poll_status;
pub use adapter_poll_status::AdapterPollStatus;

mod normalized_adapter_event;
pub use normalized_adapter_event::NormalizedAdapterEvent;

mod ingress_event;
pub use ingress_event::IngressEvent;

mod ingress_target;
pub use ingress_target::IngressTarget;

mod ingress_admission;
pub use ingress_admission::IngressAdmission;

mod ingress_inbox_entry;
pub use ingress_inbox_entry::IngressInboxEntry;

mod ingress_event_record;
pub use ingress_event_record::IngressEventRecord;

mod ingress_promotion;
pub use ingress_promotion::IngressPromotion;

mod node_transition;
pub use node_transition::NodeTransition;

mod node_transition_stat;
pub use node_transition_stat::NodeTransitionStat;

mod external_item;
pub use external_item::ExternalItem;

mod approval_request;
pub use approval_request::ApprovalRequest;

mod gate;
pub use gate::Gate;

mod automation_event;
pub use automation_event::AutomationEvent;

mod catalog_item;
pub use catalog_item::CatalogItem;

mod idempotency_key;
pub use idempotency_key::IdempotencyKey;

mod idempotency_claim_request;
pub use idempotency_claim_request::IdempotencyClaimRequest;

mod idempotency_release_request;
pub use idempotency_release_request::IdempotencyReleaseRequest;

mod idempotency_complete_request;
pub use idempotency_complete_request::IdempotencyCompleteRequest;

mod idempotent_action_result;
pub use idempotent_action_result::IdempotentActionResult;
