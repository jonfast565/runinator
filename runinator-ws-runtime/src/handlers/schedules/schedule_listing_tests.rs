use super::*;

use runinator_models::json;

fn workflow_declaring(triggers: Value) -> WorkflowDefinition {
    serde_json::from_value(
        json!({
            "id": Uuid::now_v7(),
            "name": "nightly",
            "definition": { "start": "start", "nodes": [], "metadata": { "triggers": triggers } }
        })
        .into(),
    )
    .unwrap()
}

fn cron_trigger(workflow_id: Uuid, configuration: Value, metadata: Value) -> WorkflowTrigger {
    WorkflowTrigger {
        id: Some(Uuid::now_v7()),
        workflow_id,
        kind: WorkflowTriggerKind::Cron,
        enabled: true,
        configuration,
        next_execution: None,
        blackout_start: None,
        blackout_end: None,
        metadata,
        created_at: None,
        updated_at: None,
    }
}

#[test]
fn recorded_declaration_index_wins_over_content_matching() {
    let workflow = workflow_declaring(json!([
        { "kind": "cron", "cron": "0 1 * * *" },
        { "kind": "cron", "cron": "0 1 * * *" }
    ]));
    let trigger = cron_trigger(
        workflow.id.unwrap(),
        json!({ "cron": "0 1 * * *" }),
        json!({ "managed_by": "rexrap", "declaration_index": 1 }),
    );

    assert_eq!(declaration_index(&workflow, &trigger), Some(1));
}

#[test]
fn legacy_rows_resolve_only_an_unambiguous_schedule_match() {
    let workflow = workflow_declaring(json!([
        { "kind": "chained", "target_workflow": "other" },
        { "kind": "cron", "cron": "0 1 * * *" },
        { "kind": "cron", "cron": "0 2 * * *" },
        { "kind": "cron", "cron": "0 2 * * *" }
    ]));
    let legacy = json!({ "managed_by": "rexrap" });
    let id = workflow.id.unwrap();

    let unique = cron_trigger(id, json!({ "cron": "0 1 * * *" }), legacy.clone());
    assert_eq!(declaration_index(&workflow, &unique), Some(1));
    let ambiguous = cron_trigger(id, json!({ "cron": "0 2 * * *" }), legacy);
    assert_eq!(declaration_index(&workflow, &ambiguous), None);
}

#[test]
fn manual_and_pipeline_owned_rows_have_no_declaration() {
    let workflow = workflow_declaring(json!([{ "kind": "cron", "cron": "0 1 * * *" }]));
    let id = workflow.id.unwrap();

    let manual = cron_trigger(id, json!({ "cron": "0 1 * * *" }), json!({}));
    assert_eq!(declaration_index(&workflow, &manual), None);
    let pipeline_owned = cron_trigger(
        id,
        json!({ "cron": "0 1 * * *", "pipeline_id": Uuid::now_v7() }),
        json!({ "managed_by": "rexrap", "declaration_index": 0 }),
    );
    assert_eq!(declaration_index(&workflow, &pipeline_owned), None);
}
