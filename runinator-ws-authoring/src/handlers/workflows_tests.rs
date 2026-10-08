//! workflow HTTP authoring boundary tests.

use super::*;

fn workflow() -> WorkflowDefinition {
    WorkflowDefinition {
        id: None,
        name: "portable".into(),
        key: Some("portable".into()),
        namespace: Some("runinator.tests".into()),
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        output_type: Default::default(),
        definition: Default::default(),
        created_at: None,
        updated_at: None,
    }
}

#[test]
fn accepts_only_rexrap_portable_graph_sidecars() {
    let mut portable = workflow();
    portable
        .definition
        .extra
        .insert("ui".into(), runinator_models::json!({ "layout": {} }));
    portable.definition.metadata = runinator_models::json!({ "owner_note": "portable" });
    assert_eq!(rexrap_boundary_error(&portable), None);

    let mut derived = workflow();
    derived.definition.metadata = runinator_models::json!({ "artifact_refs": { "settings": [] } });
    assert_eq!(rexrap_boundary_error(&derived), None);

    let mut definitions = workflow();
    definitions
        .definition
        .defs
        .insert("template".into(), runinator_models::json!({}));
    assert!(
        rexrap_boundary_error(&definitions)
            .expect("$defs rejected")
            .contains("$defs")
    );

    let mut extra = workflow();
    extra
        .definition
        .extra
        .insert("hidden".into(), Value::Bool(true));
    assert!(
        rexrap_boundary_error(&extra)
            .expect("unknown extra rejected")
            .contains("hidden")
    );

    let mut managed = workflow();
    managed.definition.metadata = runinator_models::json!({ "managed_by": "functions" });
    assert!(
        rexrap_boundary_error(&managed)
            .expect("managed marker rejected")
            .contains("managed_by")
    );
}

#[test]
fn identity_validation_reports_required_fields_before_identifier_errors() {
    let mut proposed = workflow();
    proposed.namespace = None;
    proposed.key = None;
    assert_eq!(
        workflow_identity_error(&proposed, &[]).as_deref(),
        Some("workflow namespace is required")
    );

    proposed.namespace = Some("invalid-path".into());
    assert_eq!(
        workflow_identity_error(&proposed, &[]).as_deref(),
        Some("workflow stable key is required")
    );

    proposed.key = Some("invalid-key".into());
    assert_eq!(
        workflow_identity_error(&proposed, &[]).as_deref(),
        Some("workflow namespace must be a dotted REXRAP identifier path")
    );

    proposed.namespace = Some("runinator.tests".into());
    assert_eq!(
        workflow_identity_error(&proposed, &[]).as_deref(),
        Some("workflow stable key must be a REXRAP identifier")
    );
}

#[test]
fn stable_key_collisions_are_tenant_scoped_and_allow_the_same_workflow() {
    let mut proposed = workflow();
    proposed.id = Some(Uuid::new_v4());
    proposed.org_id = Some(Uuid::new_v4());
    assert_eq!(
        workflow_identity_error(&proposed, &[proposed.clone()]),
        None
    );

    let mut existing = proposed.clone();
    existing.id = Some(Uuid::new_v4());
    existing.namespace = Some("another.namespace".into());
    assert_eq!(
        workflow_identity_error(&proposed, &[existing.clone()]).as_deref(),
        Some("workflow stable key 'portable' is already in use in this scope")
    );

    existing.org_id = None;
    assert_eq!(workflow_identity_error(&proposed, &[existing]), None);
}
