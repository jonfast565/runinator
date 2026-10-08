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
