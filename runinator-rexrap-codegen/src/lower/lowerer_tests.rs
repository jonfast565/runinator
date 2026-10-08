//! action and trigger metadata contracts.
use super::*;

#[test]
fn forward_and_compensation_actions_preserve_call_modifiers() {
    let document = runinator_rexrap_syntax::parse_document(
        r#"workflow "Actions" {
            do {
                @timeout(12s) @tags("a", "b") @mcp @runner("local")
                @workspace("shared") @profile("development") @idempotent(key: "once")
                let call = console.run(command: "go") compensate
                    @timeout(12s) @tags("a", "b") @mcp @runner("local")
                    @workspace("shared") @profile("development") @idempotent(key: "once")
                    console.run(command: "go")
            }
        }"#,
    )
    .expect("parse action");
    let stmt = &document.workflows[0].body[0];
    let StmtKind::Action(action) = &stmt.kind else {
        panic!("expected action");
    };
    let mut lowerer = Lowerer::new();
    lowerer
        .lower_action(action, stmt, "call", "end")
        .expect("lower action");
    let node = &lowerer.nodes[0];
    let expected = runinator_models::json!({
        "provider": "console",
        "function": "run",
        "configuration": { "command": "go" },
        "timeout_seconds": 12,
        "tags": ["a", "b"],
        "mcp_enabled": true,
        "required_labels": { "runner": "local" },
        "workspace_affinity": "shared",
        "execution_profile": {
            "reference": {
                "kind": "execution_profile",
                "id": "00000000-0000-0000-0000-000000000000",
                "authored_path": { "key": "development" }
            }
        },
        "idempotency_key": "once"
    });
    assert_eq!(node.get("action"), Some(&expected));
    assert_eq!(node.get("compensation"), Some(&expected));
    assert_eq!(
        node.pointer("/transitions/on_success/$node"),
        Some(&Value::from("end"))
    );
}

#[test]
fn detach_preserves_validation_and_runtime_marker() {
    let mut lowerer = Lowerer::new();
    let document =
        runinator_rexrap_syntax::parse_document(r#"workflow "Detach" { do { detach job } }"#)
            .expect("parse detach");
    let stmt = &document.workflows[0].body[0];
    let error = lowerer
        .lower_detach("job", stmt, "drop", "end")
        .expect_err("unknown handle");
    assert!(
        error
            .to_string()
            .contains("must reference an earlier `async` binding")
    );
    assert!(lowerer.nodes.is_empty());
    lowerer
        .task_bindings
        .insert("job".into(), TaskBinding::Provider);
    lowerer
        .lower_detach("job", stmt, "drop", "end")
        .expect("detach known handle");
    assert_eq!(
        lowerer.nodes[0],
        runinator_models::json!({
            "id": "drop",
            "kind": "transform",
            "parameters": { "detach": "job", "bindings": {} },
            "transitions": { "on_success": { "$node": "end" } }
        })
    );
}

#[test]
fn cron_and_schedule_catchup_preserve_options_and_omissions() {
    let document = runinator_rexrap_syntax::parse_document(
        r#"workflow "Triggers" {
            trigger cron "0 * * * *" catchup fire_all max 7
            trigger schedule { timezone: "UTC" } catchup fire_all max 7
            trigger cron "0 * * * *" catchup skip grace 5m
            trigger schedule { timezone: "UTC" } catchup skip grace 5m
            trigger cron "0 * * * *" catchup fire_once
            trigger schedule { timezone: "UTC" }
            do {}
        }"#,
    )
    .expect("parse triggers");
    let specs = Lowerer::new()
        .lower_triggers(&document.workflows[0].triggers)
        .expect("lower triggers");
    let catchup = runinator_models::json!({ "policy": "fire_all", "max_slots": 7 });
    assert_eq!(specs[0].get("catchup"), Some(&catchup));
    assert_eq!(specs[1].get("catchup"), Some(&catchup));
    assert_eq!(
        specs[4].get("catchup"),
        Some(&runinator_models::json!({ "policy": "fire_once" }))
    );
    let skip = runinator_models::json!({ "policy": "skip", "grace_seconds": 300 });
    assert_eq!(specs[2].get("catchup"), Some(&skip));
    assert_eq!(specs[3].get("catchup"), Some(&skip));
    assert!(specs[5].get("catchup").is_none());
}
