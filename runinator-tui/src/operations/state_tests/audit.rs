//! Detail controls, asynchronous refreshes, history navigation, and action routing.
use super::*;
use crate::operations::{action::Action, operations_test_server::OperationsTestServer};

fn progress() -> RunProgress {
    RunProgress {
        id: uuid::Uuid::now_v7(),
        kind: ProgressKind::Pipeline,
        mode: ProgressMode::Graph,
        rows: vec![ProgressRow {
            name: "member".into(),
            effect_id: None,
            member_run_id: Some(uuid::Uuid::now_v7()),
            status: "running".into(),
            links: String::new(),
            visits: 1,
            attempt: Some(1),
            error: None,
            created_ms: None,
            active_ms: None,
            finished_ms: None,
            timed: false,
        }],
        summary: vec!["summary".into()],
        json: vec!["{}".into()],
        effects: vec![],
        journal: vec![],
        inspection: None,
        inspection_scroll: 0,
        artifacts: vec![],
        artifact_selected: 0,
        download_path: None,
        pending_overwrite: None,
        selected: 0,
        stale: false,
        updated_at: Instant::now(),
        updated_ms: 0,
    }
}

fn delivery(adapter_id: uuid::Uuid) -> AdapterDeliveryRecord {
    serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::now_v7(), "origin": {"adapter_id": adapter_id, "revision": 1},
        "state": "failed", "preview": {}, "outcome": {},
        "received_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap()
}

fn client(server: &OperationsTestServer) -> Client {
    Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap()
}

#[tokio::test]
async fn ctrl_c_exits_every_modal_and_is_allowed_during_a_pending_request() {
    let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for context in 0..8 {
        let mut state = state();
        match context {
            0 => state.detail = Some(("detail".into(), vec![])),
            1 => state.progress = Some(progress()),
            2 => {
                let mut progress = progress();
                progress.inspection = Some(vec![]);
                state.progress = Some(progress);
            }
            3 => {
                let mut progress = progress();
                progress.download_path = Some("path".into());
                state.progress = Some(progress);
            }
            4 => {
                let mut progress = progress();
                progress.pending_overwrite = Some("path".into());
                state.progress = Some(progress);
            }
            5 => state.active_adapter = Some(uuid::Uuid::now_v7()),
            6 => state.input = Some(InputMode::Command(String::new())),
            _ => {
                state.input = Some(InputMode::Confirm(ConfirmAction::Cancel(
                    uuid::Uuid::now_v7(),
                )))
            }
        }
        assert!(state.safe_while_busy(key));
        let routed = state
            .ui_key(key, ratatui::layout::Rect::new(0, 0, 100, 24))
            .unwrap();
        assert!(
            state.handle_input(routed).await.unwrap(),
            "context {context}"
        );
    }
}

#[tokio::test]
async fn enter_in_summary_json_help_and_download_does_not_open_a_member_run() {
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 500, "{}".into())).await;
    for mode in [
        ProgressMode::Summary,
        ProgressMode::Json,
        ProgressMode::Help,
    ] {
        let mut state = state();
        state.client = client(&server);
        let mut progress = progress();
        progress.mode = mode;
        let id = progress.id;
        state.progress = Some(progress);
        state
            .handle_input(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
            .await
            .unwrap();
        assert_eq!(state.progress.as_ref().unwrap().id, id);
        assert!(
            !Action::contextual(&state)
                .iter()
                .any(|action| action.label == "Investigate")
        );
    }
    assert!(server.calls.lock().unwrap().is_empty());
}

#[test]
fn refreshing_progress_preserves_current_mode_inspection_and_row_identity() {
    let mut progress = progress();
    let mut other = progress.rows[0].clone();
    other.name = "other".into();
    progress.rows.push(other);
    progress.selected = 1;
    progress.inspection = Some(vec!["receipt".into()]);
    progress.download_path = Some("path".into());
    let mut update = progress.clone();
    update.rows.reverse();
    update.inspection = None;
    progress.apply_refresh(update);
    assert_eq!(progress.selected, 0);
    assert_eq!(progress.rows[0].name, "other");
    assert_eq!(progress.inspection.as_ref().unwrap(), &["receipt"]);
    assert_eq!(progress.download_path.as_deref(), Some("path"));
    let mut update = progress.clone();
    update.rows.clear();
    progress.apply_refresh(update);
    assert_eq!(progress.selected, 0);
    progress.mode = ProgressMode::Json;
    progress.json = vec!["line".into(); 20];
    progress.selected = 15;
    let mut update = progress.clone();
    update.rows = vec![];
    update.json.truncate(18);
    progress.apply_refresh(update);
    assert_eq!(progress.selected, 15);
}

#[test]
fn failed_progress_refresh_keeps_last_successful_data_and_clock() {
    let mut progress = progress();
    let mut update = progress.clone();
    update.stale = true;
    update.rows.clear();
    update.updated_ms = 999;
    progress.apply_refresh(update);
    assert!(progress.stale);
    assert_eq!(progress.rows.len(), 1);
    assert_eq!(progress.updated_ms, 0);
}

#[test]
fn nested_ingress_detail_offers_only_the_commands_that_its_handler_accepts() {
    let mut state = state();
    state.active_adapter = Some(uuid::Uuid::now_v7());
    state.detail = Some(("attempts".into(), vec![]));
    assert_eq!(
        Action::contextual(&state)
            .iter()
            .map(|action| action.label.as_str())
            .collect::<Vec<_>>(),
        vec!["Back"]
    );
}

#[tokio::test]
async fn ingress_refresh_keeps_delivery_selection_and_reports_failed_attempts() {
    let id = uuid::Uuid::now_v7();
    let first = delivery(id);
    let second = delivery(id);
    let selected = second.id;
    let json = serde_json::to_string(&vec![second.clone(), first.clone()]).unwrap();
    let server = OperationsTestServer::start(move |request| {
        if request.contains("/deliveries ") {
            (Duration::ZERO, 200, json.clone())
        } else if request.contains("/attempts ") {
            (Duration::ZERO, 500, "{}".into())
        } else {
            (Duration::ZERO, 200, "[]".into())
        }
    })
    .await;
    let mut state = state();
    state.client = client(&server);
    state.tab = Tab::Ingress;
    state.active_adapter = Some(id);
    state.adapter_deliveries = vec![first, second];
    state.selected = 1;
    state.refresh_auxiliary().await;
    assert_eq!(state.item_count(), 2);
    assert_eq!(state.selected_id(), Some(selected.to_string()));
    assert!(
        state
            .source_errors
            .get("Ingress")
            .unwrap()
            .contains("attempts unavailable")
    );
    state.refresh().await;
    assert_eq!(
        state.selected_id(),
        Some(selected.to_string()),
        "catalog refresh must not clamp delivery selection"
    );
}

#[tokio::test]
async fn automatic_history_refresh_skips_empty_permission_filtered_pages() {
    for pipeline in [false, true] {
        let run = if pipeline {
            serde_json::json!({"id": uuid::Uuid::now_v7(), "pipeline_id": uuid::Uuid::now_v7(), "status": "succeeded", "parameters": {}, "state": {}, "created_at": "2026-01-01T00:00:00Z"})
        } else {
            serde_json::to_value(workflow_run("succeeded", false)).unwrap()
        };
        let page = serde_json::json!({"items": [run], "next_cursor": null}).to_string();
        let server = OperationsTestServer::start(move |request| {
            let body = if request.contains("/page?") && request.contains("cursor=visible") {
                page.clone()
            } else if request.contains("/page?") {
                "{\"items\":[],\"next_cursor\":\"visible\"}".into()
            } else {
                "[]".into()
            };
            (Duration::ZERO, 200, body)
        })
        .await;
        let mut state = state();
        state.client = client(&server);
        state.tab = if pipeline {
            Tab::PipelineRuns
        } else {
            Tab::WorkflowRuns
        };
        state.refresh().await;
        assert_eq!(state.item_count(), 1);
        let request = if pipeline {
            &state.pipeline_page_request
        } else {
            &state.workflow_page_request
        };
        assert_eq!(request.cursor.as_deref(), Some("visible"));
    }
}

#[tokio::test]
async fn failed_page_navigation_retains_cursor_and_back_stack_for_retry() {
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 500, "{}".into())).await;
    let mut state = state();
    state.client = client(&server);
    state.workflow_page_request.cursor = Some("current".into());
    state.workflow_page = Some(RunPage {
        items: vec![workflow_run("running", false)],
        next_cursor: Some("next".into()),
    });
    state.workflow_previous = vec![Some("previous".into())];
    state.next_run_page(false).await;
    assert_eq!(
        state.workflow_page_request.cursor.as_deref(),
        Some("current")
    );
    assert_eq!(state.workflow_previous, vec![Some("previous".into())]);
    state.previous_run_page(false).await;
    assert_eq!(
        state.workflow_page_request.cursor.as_deref(),
        Some("current")
    );
    assert_eq!(state.workflow_previous, vec![Some("previous".into())]);
}

#[tokio::test]
async fn parent_run_link_opens_progress_despite_old_history_filters() {
    let id = uuid::Uuid::now_v7();
    let detail = serde_json::json!({"run": {"id": id, "pipeline_id": uuid::Uuid::now_v7(), "status": "succeeded", "parameters": {}, "state": {}, "created_at": "2026-01-01T00:00:00Z"}, "members": [], "attempts": [], "edges": []}).to_string();
    let server = OperationsTestServer::start(move |_| (Duration::ZERO, 200, detail.clone())).await;
    let mut state = state();
    state.client = client(&server);
    state.filters[Tab::PipelineRuns.index()] = "hides target".into();
    state.pipeline_page_request.status = Some("failed".into());
    state.jump_to_pipeline_run(id).await;
    assert_eq!(state.tab, Tab::PipelineRuns);
    assert_eq!(state.progress.as_ref().unwrap().id, id);
}

#[tokio::test]
async fn run_controls_use_the_filtered_selected_id_and_cancel_only_after_confirmation() {
    for pipeline in [false, true] {
        for key in ['p', 'u', 'x'] {
            let server = OperationsTestServer::start(|request| {
                (
                    Duration::ZERO,
                    200,
                    if request.starts_with("POST ") {
                        "{\"success\":true,\"message\":\"accepted\"}"
                    } else {
                        "[]"
                    }
                    .into(),
                )
            })
            .await;
            let mut state = state();
            state.client = client(&server);
            let first = workflow_run("running", false);
            let selected = workflow_run("running", false);
            let id = selected.id;
            if pipeline {
                let make = |run: WorkflowRun| {
                    serde_json::from_value(serde_json::json!({"id": run.id, "pipeline_id": run.workflow_id, "status": "running", "parameters": {}, "state": {}, "created_at": "2026-01-01T00:00:00Z"})).unwrap()
                };
                state.pipeline_runs = vec![make(first), make(selected)];
                state.tab = Tab::PipelineRuns;
            } else {
                state.runs = vec![first, selected];
                state.tab = Tab::WorkflowRuns;
            }
            state.query = id.to_string();
            state
                .handle_input(KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE))
                .await
                .unwrap();
            if key == 'x' {
                assert!(server.calls.lock().unwrap().is_empty());
                state
                    .handle_input(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE))
                    .await
                    .unwrap();
            }
            let calls = server.calls.lock().unwrap();
            let posts = calls
                .iter()
                .filter(|call| call.starts_with("POST "))
                .collect::<Vec<_>>();
            assert_eq!(posts.len(), 1);
            let action = match key {
                'p' => "pause",
                'u' => "resume",
                _ => "cancel",
            };
            let resource = if pipeline {
                "pipeline_runs"
            } else {
                "workflow_runs"
            };
            assert!(
                posts[0].starts_with(&format!("POST /{resource}/{id}/{action} ")),
                "{}",
                posts[0]
            );
        }
    }
}

fn mission() -> OrchestrationBinding {
    serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::now_v7(), "admission_id": uuid::Uuid::now_v7(), "scope": "mission.audit", "correlation_key": "audit", "generation": 1,
        "pipeline_id": uuid::Uuid::now_v7(), "pipeline_revision": 1, "pipeline_digest": "digest", "policy": {}, "status": "running",
        "current_attempt": 1, "current_epoch": 1, "last_reduced_sequence": 0, "version": 1,
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    })).unwrap()
}

#[tokio::test]
async fn partial_mission_details_report_unavailable_counts_and_current_status() {
    let cached = mission();
    let mut latest = cached.clone();
    latest.status = runinator_models::orchestration::OrchestrationStatus::Waiting;
    let json = serde_json::to_string(&latest).unwrap();
    let path = format!("GET /orchestrations/{} ", cached.id);
    let server = OperationsTestServer::start(move |request| {
        if request.starts_with(&path) {
            (Duration::ZERO, 200, json.clone())
        } else {
            (Duration::ZERO, 500, "{}".into())
        }
    })
    .await;
    let mut state = state();
    state.client = client(&server);
    state.tab = Tab::Missions;
    state.missions = vec![cached];
    state.inspect_mission().await;
    let lines = &state.detail.as_ref().unwrap().1;
    assert!(lines.iter().any(|line| line == "Status: waiting"));
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("Epochs: unavailable"))
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("Evidence entries: unavailable"))
    );
    assert!(state.status.contains("incomplete"));
}

#[tokio::test]
async fn approval_and_delivery_actions_use_selected_records_and_enforce_confirmation() {
    let server = OperationsTestServer::start(|request| {
        (
            Duration::ZERO,
            200,
            if request.starts_with("POST ") {
                "{}"
            } else {
                "[]"
            }
            .into(),
        )
    })
    .await;
    let mut state = state();
    state.client = client(&server);
    state.tab = Tab::Attention;
    let effect_id = uuid::Uuid::now_v7();
    state.approvals = vec![serde_json::json!({"effect_id": effect_id}).into()];
    state
        .handle_input(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(
        server
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call.starts_with(&format!("POST /workflow_effects/{effect_id}/settle ")))
    );
    server.calls.lock().unwrap().clear();
    let adapter = uuid::Uuid::now_v7();
    let selected = delivery(adapter);
    let id = selected.id;
    state.tab = Tab::Ingress;
    state.active_adapter = Some(adapter);
    state.adapter_deliveries = vec![selected];
    state.selected = 0;
    state
        .handle_input(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(server.calls.lock().unwrap().is_empty());
    state
        .handle_input(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(
        server
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call.starts_with(&format!(
                "POST /orchestrations/adapters/{adapter}/deliveries/{id}/drop "
            )))
    );
}

#[test]
fn action_menu_hides_terminal_member_and_paused_ingress_controls() {
    for (status, member) in [("succeeded", false), ("running", true)] {
        let mut state = state();
        state.tab = Tab::WorkflowRuns;
        state.runs = vec![workflow_run(status, member)];
        assert!(
            !Action::contextual(&state)
                .iter()
                .any(|action| matches!(action.key.code, KeyCode::Char('p' | 'u' | 'x')))
        );
    }
    let mut state = state();
    let id = uuid::Uuid::now_v7();
    let mut selected = delivery(id);
    selected.state = "held".into();
    selected.hold_mode = Some(ExternalIngressGateMode::Paused);
    state.active_adapter = Some(id);
    state.adapter_deliveries = vec![selected];
    assert!(
        !Action::contextual(&state)
            .iter()
            .any(|action| matches!(action.key.code, KeyCode::Char('a' | 't' | 'd')))
    );
}

#[tokio::test]
async fn ctrl_r_refreshes_open_progress_in_the_real_event_loop() {
    use ratatui::crossterm::event::Event;
    let run = workflow_run("running", false);
    let id = run.id;
    let detail = format!("{{\"run\":{}}}", serde_json::to_string(&run).unwrap());
    let path = format!("GET /workflow_runs/{id} ");
    let route = path.clone();
    let server = OperationsTestServer::start(move |request| {
        (
            Duration::ZERO,
            200,
            if request.starts_with(&route) {
                detail.clone()
            } else {
                "[]".into()
            },
        )
    })
    .await;
    let mut state = state();
    state.client = client(&server);
    let mut progress = progress();
    progress.id = id;
    progress.kind = ProgressKind::Workflow;
    state.progress = Some(progress);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let start = Instant::now();
    let mut events = std::collections::VecDeque::from([
        (
            Duration::from_millis(2100),
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        ),
        (
            Duration::from_millis(2450),
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        ),
    ]);
    tokio::time::timeout(
        Duration::from_secs(5),
        state.run_loop(&mut terminal, || {
            Ok(events
                .front()
                .filter(|(at, _)| start.elapsed() >= *at)
                .map(|_| ())
                .and_then(|_| events.pop_front())
                .map(|(_, key)| Event::Key(key)))
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        server
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| call.starts_with(&path))
            .count()
            >= 2
    );
}

#[tokio::test]
async fn definition_failures_keep_cached_data_but_label_it_stale() {
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 500, "{}".into())).await;
    for pipeline_view in [false, true] {
        let mut state = state();
        state.client = client(&server);
        if pipeline_view {
            state.tab = Tab::Pipelines;
            state.pipelines = vec![pipeline(false)];
        } else {
            state.tab = Tab::Workflows;
            state.workflows = vec![workflow_fixture("cached")];
        }
        state
            .handle_input(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
            .await
            .unwrap();
        assert!(state.detail.as_ref().unwrap().1[0].contains("cached definition"));
        assert!(state.status.contains("triggers unavailable"));
    }
}

#[test]
fn a_valid_old_local_snapshot_is_stale_and_its_data_remains_visible() {
    let path =
        std::env::temp_dir().join(format!("runinator-tui-snapshot-{}", uuid::Uuid::now_v7()));
    let data = serde_json::json!({
        "version": 2, "host_id": "local", "host_kind": "standalone", "pid": std::process::id(),
        "started_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z", "log_location": "/tmp/log",
        "components": [{"id": "broker", "kind": "broker", "status": "running", "restarts": 0}]
    });
    std::fs::write(&path, data.to_string()).unwrap();
    let mut state = state();
    state.tab = Tab::Components;
    state.local_path = Some(path.clone());
    state.refresh_local();
    assert!(
        state
            .source_errors
            .get("Local host")
            .unwrap()
            .contains("stale")
    );
    let screen = screen_text(&rendered(&state, 100, 24));
    assert!(screen.contains("broker"));
    assert!(screen.contains("STALE"));
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn ingress_back_and_tab_switch_restore_the_catalog_selection() {
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 200, "[]".into())).await;
    let mut state = state();
    state.client = client(&server);
    state.tab = Tab::Ingress;
    state.adapters = (0..3).map(|index| serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::now_v7(), "name": format!("adapter {index}"), "kind": "webhook", "current_revision": 1,
        "enabled": true, "endpoint_identity": format!("endpoint {index}"), "has_admitted_binding": false,
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"
    })).unwrap()).collect();
    state.selected = 2;
    state
        .handle_input(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
        .await
        .unwrap();
    state
        .handle_input(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
        .await
        .unwrap();
    assert_eq!(state.selected, 2);
    state
        .handle_input(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
        .await
        .unwrap();
    state.switch_tab(Tab::System);
    state.switch_tab(Tab::Ingress);
    assert_eq!(state.selected, 2);
    assert!(state.active_adapter.is_none());
}

#[tokio::test]
async fn successful_delivery_load_does_not_clear_a_catalog_error_until_full_refresh() {
    let server = OperationsTestServer::start(|_| (Duration::ZERO, 200, "[]".into())).await;
    let mut state = state();
    state.client = client(&server);
    state.tab = Tab::Ingress;
    let id = uuid::Uuid::now_v7();
    state.active_adapter = Some(id);
    state
        .source_errors
        .insert("Ingress".into(), "adapter health refresh failed".into());
    state.load_adapter(id).await;
    assert!(state.source_errors.contains_key("Ingress"));
    state
        .handle_input(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL))
        .await
        .unwrap();
    assert!(!state.source_errors.contains_key("Ingress"));
    assert!(state.source_updated.contains_key("Ingress"));
}
