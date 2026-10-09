//! run history, component filtering, and ingress refresh presentation.

use super::*;
use crate::operations::operations_test_server::OperationsTestServer;

fn pipeline_run(status: &str) -> PipelineRun {
    serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::now_v7(), "pipeline_id": uuid::Uuid::now_v7(),
        "status": status, "parameters": {}, "state": {},
        "created_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap()
}

fn adapter(name: &str) -> AdapterDefinition {
    serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::now_v7(), "name": name, "kind": "webhook",
        "current_revision": 1, "enabled": true, "endpoint_identity": name,
        "has_admitted_binding": false,
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap()
}

#[tokio::test]
async fn completed_runs_render_by_default_and_active_only_explains_hidden_history() {
    let mut state = state();
    let workflow = workflow_fixture("Completed workflow");
    let mut run = workflow_run("succeeded", false);
    run.workflow_id = workflow.id.unwrap();
    state.workflows = vec![workflow];
    state.runs = vec![run];
    state.pipeline_runs = vec![pipeline_run("succeeded")];
    for tab in [Tab::WorkflowRuns, Tab::PipelineRuns] {
        state.tab = tab;
        state
            .source_updated
            .insert(tab.name().into(), Instant::now());
        assert_eq!(state.item_count(), 1);
        let screen = screen_text(&rendered(&state, 100, 24));
        assert!(screen.contains("succeeded"));
        assert!(screen.contains("history"));
        state
            .handle_input(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(state.item_count(), 0);
        let screen = screen_text(&rendered(&state, 100, 24));
        assert!(screen.contains("active only"));
        assert!(screen.contains("Press h to show completed"));
    }
}

#[tokio::test]
async fn refresh_updates_the_current_history_page_and_preserves_filter_cursor_and_selection() {
    let mut state = state();
    let workflow = workflow_run("succeeded", false);
    let pipeline = pipeline_run("succeeded");
    let workflow_json = serde_json::to_string(&workflow).unwrap();
    let pipeline_json = serde_json::to_string(&pipeline).unwrap();
    let server = OperationsTestServer::start(move |request| {
        let body = if request.starts_with("GET /workflow_runs/page?") {
            format!("{{\"items\":[{workflow_json}],\"next_cursor\":\"next\"}}")
        } else if request.starts_with("GET /pipeline_runs/page?") {
            format!("{{\"items\":[{pipeline_json}],\"next_cursor\":\"next\"}}")
        } else {
            "[]".into()
        };
        (Duration::ZERO, 200, body)
    })
    .await;
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    for tab in [Tab::WorkflowRuns, Tab::PipelineRuns] {
        state.tab = tab;
        let request = if tab == Tab::WorkflowRuns {
            let mut previous = workflow.clone();
            previous.status = "running".try_into().unwrap();
            state.workflow_page = Some(RunPage {
                items: vec![previous],
                next_cursor: None,
            });
            &mut state.workflow_page_request
        } else {
            let mut previous = pipeline.clone();
            previous.status = "running".try_into().unwrap();
            state.pipeline_page = Some(RunPage {
                items: vec![previous],
                next_cursor: None,
            });
            &mut state.pipeline_page_request
        };
        request.cursor = Some("current".into());
        request.status = Some("succeeded".into());
        let selected = state.selected_id();
        state.refresh().await;
        assert_eq!(state.selected_id(), selected);
        let screen = screen_text(&rendered(&state, 100, 24));
        assert!(screen.contains("succeeded"));
        let calls = server.calls.lock().unwrap();
        let prefix = if tab == Tab::WorkflowRuns {
            "GET /workflow_runs/page?"
        } else {
            "GET /pipeline_runs/page?"
        };
        let request = calls.iter().find(|call| call.starts_with(prefix)).unwrap();
        assert!(request.contains("cursor=current"));
        assert!(request.contains("status=succeeded"));
    }
}

#[test]
fn component_search_keeps_counts_rows_and_inspection_aligned() {
    let mut state = state();
    state.tab = Tab::Components;
    state.local_snapshot = Some(
        serde_json::from_value(serde_json::json!({
            "version": 2, "host_id": "local", "host_kind": "standalone", "pid": 1,
            "started_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z",
            "log_location": "/tmp/runinator.log", "components": [
                {"id": "broker", "kind": "broker", "status": "running", "restarts": 0},
                {"id": "local-worker", "kind": "worker", "status": "running", "restarts": 0}
            ]
        }))
        .unwrap(),
    );
    state.replicas = Some(serde_json::from_value(serde_json::json!({
        "counts": {"workers": 1, "wakers": 0, "webservices": 0},
        "replicas": [{
            "replica_id": uuid::Uuid::now_v7(), "replica_type": "worker",
            "instance_id": "remote-worker", "runtime_id": "remote", "status": "live",
            "first_seen_at": "2026-01-01T00:00:00Z", "last_heartbeat_at": "2026-01-01T00:00:00Z",
            "last_seen_at": "2026-01-01T00:00:00Z"
        }]
    })).unwrap());
    state.query = "worker".into();
    assert_eq!(state.item_count(), 2);
    let screen = screen_text(&rendered(&state, 100, 24));
    assert!(screen.contains("local-worker"));
    assert!(screen.contains("remote-worker"));
    assert!(!screen.contains("broker"));
    state.inspect_component();
    assert!(state.detail.as_ref().unwrap().0.contains("local-worker"));
    state.detail = None;
    state.selected = 1;
    state.inspect_component();
    assert!(state.detail.as_ref().unwrap().0.contains("remote-worker"));
}

#[tokio::test]
async fn ingress_shows_health_and_opens_the_filtered_adapter() {
    let mut state = state();
    state.tab = Tab::Ingress;
    let first = adapter("healthy-adapter");
    let second = adapter("broken-adapter");
    let id = second.id;
    state.adapter_health = serde_json::json!([
        {"adapter": {"id": first.id}, "state": "healthy"},
        {"adapter": {"id": second.id}, "state": "failing"}
    ])
    .into();
    state.adapters = vec![first, second];
    state.query = "failing".into();
    assert_eq!(state.item_count(), 1);
    let screen = screen_text(&rendered(&state, 100, 24));
    assert!(screen.contains("broken-adapter"));
    assert!(screen.contains("failing"));
    assert!(!screen.contains("healthy-adapter"));
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 200, "[]".into())).await;
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    state
        .handle_input(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
        .await
        .unwrap();
    assert_eq!(state.active_adapter, Some(id));
    assert!(
        server
            .calls
            .lock()
            .unwrap()
            .iter()
            .all(|call| call.contains(&id.to_string()))
    );
}

#[tokio::test]
async fn auxiliary_refresh_retains_failed_data_and_clears_errors_after_recovery() {
    let mut state = state();
    state.tab = Tab::Ingress;
    state.adapters = vec![adapter("retained-adapter")];
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 503, "unavailable".into())).await;
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    state.refresh_auxiliary().await;
    assert_eq!(state.adapters.len(), 1);
    assert!(state.source_errors.contains_key("Ingress"));
    assert!(!state.source_updated.contains_key("Ingress"));
    assert!(screen_text(&rendered(&state, 100, 24)).contains("STALE"));
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 200, "[]".into())).await;
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    state.refresh_auxiliary().await;
    assert!(state.adapters.is_empty());
    assert!(!state.source_errors.contains_key("Ingress"));
    assert!(state.source_updated.contains_key("Ingress"));
}
