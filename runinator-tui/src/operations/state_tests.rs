use super::*;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

#[path = "state_tests/audit.rs"]
mod audit;
#[path = "state_tests/display.rs"]
mod display;

fn state() -> State {
    let server = "http://127.0.0.1:0".to_string();
    let client = Client::with_credentials(StaticLocator::new(server.clone()), None)
        .expect("test API client");
    State::new(client, server, None, None)
}

#[test]
fn system_view_scrolls_and_renders_on_a_short_terminal() {
    let mut state = state();
    state.tab = Tab::System;
    assert!(state.item_count() >= 2);
    state.selected = 1;
    let mut terminal = Terminal::new(TestBackend::new(50, 16)).expect("test terminal");
    terminal
        .draw(|frame| state.draw(frame))
        .expect("system page renders");
    let buffer = terminal.backend().buffer();
    let screen = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(screen.contains("System"));
    assert!(screen.contains("RUNINATOR"));
}

#[test]
fn help_overlay_has_keyboard_and_inspection_guidance() {
    let mut state = state();
    state.show_help();
    let (_, lines) = state.detail.as_ref().expect("help overlay");
    assert!(lines.iter().any(|line| line.contains("Shift-Tab")));
    assert!(lines.iter().any(|line| line.contains("Enter: inspect")));
    assert!(lines.iter().any(|line| line.contains("Gantt")));
}

#[tokio::test]
async fn command_palette_and_view_selection_survive_navigation() {
    let mut state = state();
    state.tab = Tab::System;
    state.selected = 1;
    state.query = "runtime".into();
    state.run_palette_command("Workflows").await;
    assert_eq!(state.tab, Tab::Workflows);
    state.switch_tab(Tab::System);
    assert_eq!(state.selected, 1);
    assert_eq!(state.query, "runtime");
    state.run_palette_command("unknown command").await;
    assert!(state.status.contains("unknown command"));
}

#[tokio::test]
async fn text_prompt_keeps_input_after_confirmation_dispatch() {
    let mut state = state();
    state.input = Some(InputMode::Command(String::new()));
    state
        .handle_input(KeyEvent::new(KeyCode::Char('W'), KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(matches!(state.input, Some(InputMode::Command(ref value)) if value == "W"));
}

#[tokio::test]
async fn invalid_run_filter_keeps_prompt_open() {
    let mut state = state();
    state.apply_run_filter(false, "status=not-a-status").await;
    assert!(matches!(state.input, Some(InputMode::RunFilter { .. })));
    assert!(state.status.contains("unknown run status"));
}

#[tokio::test]
async fn schedule_form_accepts_spaces_and_keeps_invalid_submission_open() {
    let mut state = state();
    state.tab = Tab::Schedules;
    state
        .handle_input(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(matches!(state.input, Some(InputMode::Form(_))));
    state
        .handle_input(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL))
        .await
        .unwrap();
    assert!(state.status.contains("choose a workflow"));
    assert!(matches!(state.input, Some(InputMode::Form(_))));
    for character in "sample".chars() {
        state
            .handle_input(KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE))
            .await
            .unwrap();
    }
    state
        .handle_input(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE))
        .await
        .unwrap();
    for character in "0 * * * *".chars() {
        state
            .handle_input(KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE))
            .await
            .unwrap();
    }
    let Some(InputMode::Form(mut editor)) = state.input.take() else {
        panic!("schedule form expected")
    };
    let FormSubmission::Schedule {
        owner,
        expression,
        timezone,
        ..
    } = editor.submit().unwrap()
    else {
        panic!("schedule expected")
    };
    assert_eq!(owner.as_deref(), Some("sample"));
    assert_eq!(expression, "0 * * * *");
    assert_eq!(timezone, "UTC");
    state.input = Some(InputMode::Form(editor));
    state
        .handle_input(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(state.input.is_none());
}

#[tokio::test]
async fn failed_schedule_refresh_retains_last_successful_data() {
    let mut state = state();
    let workflow_id = uuid::Uuid::now_v7();
    state.workflows.push(WorkflowDefinition {
        output_type: Default::default(),
        id: Some(workflow_id),
        name: "scheduled".into(),
        key: Some("scheduled".into()),
        namespace: Some("tests".into()),
        org_id: None,
        version: runinator_models::semver::SemVer::new(1, 0, 0),
        enabled: true,
        input_type: runinator_models::types::RuninatorType::Any,
        definition: runinator_models::workflows::WorkflowGraph::from_value(
            runinator_models::json!({"nodes": []}),
        )
        .unwrap(),
        created_at: None,
        updated_at: None,
    });
    state.workflow_triggers.push(WorkflowTrigger {
        id: Some(uuid::Uuid::now_v7()),
        workflow_id,
        kind: WorkflowTriggerKind::Cron,
        enabled: true,
        configuration: serde_json::json!({"cron":"* * * * *"}).into(),
        next_execution: None,
        blackout_start: None,
        blackout_end: None,
        metadata: serde_json::json!({}).into(),
        created_at: None,
        updated_at: None,
    });
    state.tab = Tab::Schedules;
    state.refresh_auxiliary().await;
    assert_eq!(state.workflow_triggers.len(), 1);
    assert!(state.status.contains("last successful"));
}

fn workflow_run(status: &str, member: bool) -> WorkflowRun {
    let mut value = serde_json::json!({
        "id": uuid::Uuid::now_v7(), "workflow_id": uuid::Uuid::now_v7(),
        "status": status, "parameters": {}, "created_at": "2026-01-01T00:00:00Z"
    });
    if member {
        value["pipeline_run_id"] = serde_json::json!(uuid::Uuid::now_v7());
    }
    serde_json::from_value(value).expect("workflow run fixture")
}

#[tokio::test]
async fn history_and_named_tab_navigation_work_on_short_screen() {
    let mut state = state();
    state.runs = vec![
        workflow_run("paused", false),
        workflow_run("waiting", false),
        workflow_run("succeeded", false),
    ];
    state.tab = Tab::WorkflowRuns;
    assert_eq!(state.filtered_runs().len(), 3);
    state
        .handle_input(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE))
        .await
        .expect("history toggle");
    assert_eq!(state.filtered_runs().len(), 2);
    state.ui_key(
        KeyEvent::new(KeyCode::Left, KeyModifiers::CONTROL),
        ratatui::layout::Rect::new(0, 0, 34, 9),
    );
    assert_eq!(state.tab, Tab::Pipelines);
    let mut terminal = Terminal::new(TestBackend::new(34, 9)).expect("test terminal");
    terminal
        .draw(|frame| state.draw(frame))
        .expect("narrow view renders");
    let screen = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(screen.contains("Pipelines"));
}

#[test]
fn member_and_terminal_runs_have_no_direct_controls() {
    assert!(
        State::workflow_control_reason(&workflow_run("running", true))
            .unwrap()
            .contains("parent pipeline")
    );
    assert!(
        State::workflow_control_reason(&workflow_run("failed", false))
            .unwrap()
            .contains("terminal")
    );
    assert!(State::workflow_control_reason(&workflow_run("waiting", false)).is_none());
}

fn pipeline(mission: bool) -> Pipeline {
    let mut value = serde_json::json!({
        "id": uuid::Uuid::now_v7(), "name": "sample",
        "defaults": {"default_parameters": {"region": "east"}}
    });
    if mission {
        value["metadata"] = serde_json::json!({"mission_authoring": {"inputs": []}, "ingress": {"scope": "mission.example"}});
    }
    serde_json::from_value(value).expect("pipeline fixture")
}

#[tokio::test]
async fn pipeline_launch_and_disable_keys_use_guided_and_confirmed_paths() {
    let mut state = state();
    state.pipelines = vec![pipeline(false), pipeline(true)];
    state.tab = Tab::Pipelines;
    state
        .handle_input(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE))
        .await
        .expect("guided launch");
    assert!(matches!(state.input, Some(InputMode::Form(_))));
    state.input = None;
    state
        .handle_input(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE))
        .await
        .expect("disable confirm");
    assert!(matches!(
        state.input,
        Some(InputMode::Confirm(ConfirmAction::DisablePipeline(_)))
    ));
    state.input = None;
    state.selected = 1;
    state
        .handle_input(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE))
        .await
        .expect("mission ingress");
    assert!(matches!(state.input, Some(InputMode::Form(_))));
}

#[test]
fn mission_epoch_cannot_be_controlled_from_pipeline_runs() {
    let run: PipelineRun = serde_json::from_value(serde_json::json!({
        "id":uuid::Uuid::now_v7(), "pipeline_id":uuid::Uuid::now_v7(),
        "status":"running", "parameters":{}, "state":{},
        "created_at":"2026-01-01T00:00:00Z", "orchestration_binding_id":uuid::Uuid::now_v7()
    }))
    .expect("pipeline run fixture");
    assert!(
        State::pipeline_control_reason(&run)
            .unwrap()
            .contains("Missions")
    );
}

#[tokio::test]
async fn progress_modes_and_short_terminal_render() {
    let mut state = state();
    state.progress = Some(RunProgress {
        id: uuid::Uuid::nil(),
        kind: ProgressKind::Workflow,
        mode: ProgressMode::Graph,
        rows: vec![ProgressRow {
            name: "first".into(),
            effect_id: None,
            member_run_id: None,
            status: "running".into(),
            links: "next → second".into(),
            visits: 1,
            attempt: Some(1),
            error: None,
            created_ms: Some(1000),
            active_ms: Some(1200),
            finished_ms: None,
            timed: true,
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
        updated_ms: 1200,
    });
    let mut terminal = Terminal::new(TestBackend::new(32, 8)).expect("test terminal");
    for key in [
        KeyCode::Char('t'),
        KeyCode::Char('s'),
        KeyCode::F(2),
        KeyCode::Char('?'),
        KeyCode::Char('g'),
    ] {
        state
            .handle_input(KeyEvent::new(key, KeyModifiers::NONE))
            .await
            .expect("mode switch");
        terminal
            .draw(|frame| state.draw(frame))
            .expect("progress renders");
    }
    assert_eq!(state.progress.as_ref().unwrap().mode, ProgressMode::Graph);
    state.progress.as_mut().unwrap().pending_overwrite = Some("/tmp/do-not-overwrite".into());
    state
        .handle_input(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE))
        .await
        .unwrap();
    assert!(state.progress.as_ref().unwrap().pending_overwrite.is_none());
    state
        .handle_input(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
        .await
        .expect("leave progress");
    assert!(state.progress.is_none());
}

fn workflow_fixture(name: &str) -> WorkflowDefinition {
    WorkflowDefinition {
        output_type: Default::default(),
        id: Some(uuid::Uuid::now_v7()),
        name: name.into(),
        key: Some(name.into()),
        namespace: Some("tests".into()),
        org_id: None,
        version: runinator_models::semver::SemVer::new(1, 0, 0),
        enabled: true,
        input_type: runinator_models::types::RuninatorType::Any,
        definition: runinator_models::workflows::WorkflowGraph::default(),
        created_at: None,
        updated_at: None,
    }
}

fn rendered(state: &State, width: u16, height: u16) -> ratatui::buffer::Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| state.draw(frame)).unwrap();
    terminal.backend().buffer().clone()
}

fn screen_text(buffer: &ratatui::buffer::Buffer) -> String {
    (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn operations_layout_is_readable_at_standard_wide_and_small_sizes() {
    use super::super::theme;
    let mut state = state();
    state.workflows = vec![
        workflow_fixture("nightly-reconciliation"),
        workflow_fixture("settlement-report"),
        workflow_fixture("position-sync"),
    ];
    state.workflows[1].enabled = false;
    state
        .source_updated
        .insert("Workflows".into(), Instant::now());
    state.refreshed_at = Some(Instant::now());
    state.status = "Ready · F4 commands · Tab focus · / search".into();
    for (width, height) in [(80, 24), (120, 35), (50, 16), (12, 5), (1, 1)] {
        let buffer = rendered(&state, width, height);
        let text = screen_text(&buffer);
        if width >= 50 {
            assert!(text.contains("nightly-reconciliation"));
            assert!(text.contains("disabled"));
            assert!(text.contains("F4"));
        }
        if width >= 80 {
            assert!(text.contains("FUNCTIONS"));
            assert!(text.contains("LAUNCH"));
        }
        if width >= 120 {
            assert!(text.contains("SELECTED / DETAIL"));
            assert!(text.contains("Input:"));
        }
        if width < 80 {
            assert_eq!(state.layout(buffer.area).sidebar.width, 0);
        }
        if width >= 50 {
            let body = state.layout(buffer.area).content;
            assert_eq!(buffer[(body.x + 1, body.y + 2)].bg, theme::AMBER);
            assert_eq!(buffer[(body.x + 1, body.y + 3)].bg, Color::Black);
        }
        if let Ok(directory) = std::env::var("RUNINATOR_TUI_PREVIEW_DIR") {
            let cells = buffer.content().iter().map(|cell| serde_json::json!({"text":cell.symbol(), "fg":format!("{:?}",cell.fg), "bg":format!("{:?}",cell.bg)})).collect::<Vec<_>>();
            std::fs::write(
                format!("{directory}/operations-{width}x{height}.json"),
                serde_json::to_vec(
                    &serde_json::json!({"width":width,"height":height,"cells":cells}),
                )
                .unwrap(),
            )
            .unwrap();
        }
    }
}

#[test]
fn keyboard_focus_and_mouse_share_navigation_and_row_geometry() {
    use ratatui::{
        crossterm::event::{MouseButton, MouseEvent, MouseEventKind},
        layout::{Position, Rect},
    };
    let mut state = state();
    state.workflows = (0..30)
        .map(|i| workflow_fixture(&format!("workflow-{i}")))
        .collect();
    let area = Rect::new(0, 0, 120, 35);
    state.ui_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE), area);
    assert_eq!(state.focus, 2);
    state.ui_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE), area);
    assert_eq!(state.focus, 0);
    state.ui_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), area);
    assert_eq!(state.tab, Tab::Pipelines);
    let layout = state.layout(area);
    state.mouse_key(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 3,
            row: layout.sidebar.y + 2,
            modifiers: KeyModifiers::NONE,
        },
        area,
    );
    assert_eq!(state.tab, Tab::Workflows);
    state.mouse_key(
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: layout.content.x + 2,
            row: layout.content.y + 3,
            modifiers: KeyModifiers::NONE,
        },
        area,
    );
    assert_eq!(state.selected, 1);
    let (rect, launch) = state
        .footer_actions(layout.footer)
        .into_iter()
        .find(|(_, action)| action.label == "Launch")
        .unwrap();
    assert!(rect.contains(Position::new(rect.x, rect.y)));
    let key = state
        .mouse_key(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: rect.x,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
            area,
        )
        .unwrap();
    assert_eq!(key, launch.key);
}

#[test]
fn command_menu_filters_selects_and_opens_a_destination() {
    let mut state = state();
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    state.ui_key(KeyEvent::new(KeyCode::F(4), KeyModifiers::NONE), area);
    for ch in "go to pipeline runs".chars() {
        state.ui_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE), area);
    }
    state.ui_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), area);
    assert_eq!(state.palette_selected, 0);
    state.ui_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), area);
    assert_eq!(state.tab, Tab::PipelineRuns);
    assert!(state.input.is_none());
}

#[test]
fn refresh_keeps_identity_and_distinguishes_failure_empty_and_filtered_empty() {
    use super::super::refresh_result::RefreshResult;
    let mut state = state();
    let a = workflow_fixture("alpha");
    let b = workflow_fixture("beta");
    RefreshResult::Workflows(vec![a.clone(), b.clone()]).apply(&mut state);
    state.selected = 1;
    RefreshResult::Workflows(vec![b.clone(), a]).apply(&mut state);
    assert_eq!(state.selected_id(), b.id.map(|id| id.to_string()));
    assert_eq!(state.selected, 0);
    RefreshResult::Failed("Workflows", "offline".into()).apply(&mut state);
    assert_eq!(state.workflows.len(), 2);
    assert!(screen_text(&rendered(&state, 80, 24)).contains("STALE"));
    RefreshResult::Workflows(vec![]).apply(&mut state);
    assert!(screen_text(&rendered(&state, 80, 24)).contains("No items yet"));
    state.query = "missing".into();
    assert!(screen_text(&rendered(&state, 80, 24)).contains("No matches"));
}

#[test]
fn busy_launch_rejects_repeated_submission_but_allows_cancel_and_navigation() {
    let mut state = state();
    state.input = Some(InputMode::Form(FormEditor::pipeline(
        PipelineLaunchForm::new(&pipeline(false)).unwrap(),
    )));
    assert!(!state.safe_while_busy(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)));
    assert!(!state.safe_while_busy(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)));
    assert!(state.safe_while_busy(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
    state.input = None;
    assert!(state.safe_while_busy(KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL)));
    assert!(!state.safe_while_busy(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)));
}

#[tokio::test]
async fn partial_refresh_delivers_fast_sources_before_a_slow_source_times_out() {
    use super::super::{operations_test_server::OperationsTestServer, refresh_result};
    let server = OperationsTestServer::start(|request| {
        if request.starts_with("GET /pipelines ") {
            (Duration::from_secs(5), 200, "[]".into())
        } else {
            (Duration::ZERO, 200, "[]".into())
        }
    })
    .await;
    let mut state = state();
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    let mut requests = refresh_result::requests(&state);
    tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(result) = requests.next().await {
            result.apply(&mut state);
            if state.source_updated.contains_key("Workflows") {
                break;
            }
        }
    })
    .await
    .expect("fast workflows must not wait for pipelines");
    assert!(!requests.is_empty());
    while let Some(result) = requests.next().await {
        result.apply(&mut state);
    }
    assert!(
        state
            .source_errors
            .get("Pipelines")
            .unwrap()
            .contains("timed out")
    );
    assert!(state.source_updated.contains_key("Workflows"));
}

#[tokio::test]
async fn launch_opens_the_created_run_and_loads_progress() {
    use super::super::operations_test_server::OperationsTestServer;
    let workflow = workflow_fixture("sample");
    let mut run = workflow_run("running", false);
    run.workflow_id = workflow.id.unwrap();
    let run_id = run.id;
    let json = serde_json::to_string(&run).unwrap();
    let server = OperationsTestServer::start(move |request| {
        let body = if request.starts_with("POST ")
            || request.starts_with(&format!("GET /workflow_runs/{run_id} "))
        {
            format!("{{\"run\":{json}}}")
        } else {
            "[]".into()
        };
        (Duration::ZERO, 200, body)
    })
    .await;
    let mut state = state();
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    state.workflows = vec![workflow];
    state.launch_json("{}").await;
    assert_eq!(state.tab, Tab::WorkflowRuns);
    assert_eq!(
        state.progress.as_ref().expect("opened live progress").id,
        run_id
    );
    assert_eq!(
        server
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|line| line.starts_with("POST "))
            .count(),
        1
    );
}

#[tokio::test]
async fn input_remains_responsive_during_refresh_and_obsolete_requests_are_dropped() {
    use super::super::operations_test_server::OperationsTestServer;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let pipelines = Arc::new(AtomicUsize::new(0));
    let observed = pipelines.clone();
    let server = OperationsTestServer::start(move |request| {
        let delay = if request.starts_with("GET /pipelines ")
            && observed.fetch_add(1, Ordering::SeqCst) > 0
        {
            Duration::from_secs(5)
        } else {
            Duration::ZERO
        };
        (delay, 200, "[]".into())
    })
    .await;
    let mut state = state();
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    let started = tokio::time::Instant::now();
    let mut keys = std::collections::VecDeque::from([
        (2100, KeyEvent::new(KeyCode::F(4), KeyModifiers::NONE)),
        (2120, KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE)),
        (2140, KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE)),
        (2160, KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE)),
        (2180, KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE)),
        (2200, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        (2400, KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)),
    ]);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    tokio::time::timeout(
        Duration::from_secs(3),
        state.run_loop(&mut terminal, || {
            Ok(keys
                .front()
                .filter(|(at, _)| started.elapsed().as_millis() >= *at)
                .copied()
                .and_then(|_| keys.pop_front())
                .map(|(_, key)| Event::Key(key)))
        }),
    )
    .await
    .expect("input must not wait on the five-second refresh")
    .unwrap();
    assert_eq!(state.tab, Tab::Logs);
    assert!(pipelines.load(Ordering::SeqCst) >= 2);
    assert!(!state.source_errors.contains_key("Pipelines"));
}

#[tokio::test]
async fn pending_launch_submits_once_and_does_not_override_later_navigation() {
    use super::super::operations_test_server::OperationsTestServer;
    let workflow = workflow_fixture("sample");
    let workflows = serde_json::to_string(&vec![workflow.clone()]).unwrap();
    let mut run = workflow_run("running", false);
    run.workflow_id = workflow.id.unwrap();
    let id = run.id;
    let run = serde_json::to_string(&run).unwrap();
    let server = OperationsTestServer::start(move |request| {
        if request.starts_with("POST ") {
            return (
                Duration::from_millis(650),
                200,
                format!("{{\"run\":{run}}}"),
            );
        }
        let body = if request.starts_with("GET /workflows ") {
            workflows.clone()
        } else if request.starts_with(&format!("GET /workflow_runs/{id} ")) {
            format!("{{\"run\":{run}}}")
        } else {
            "[]".into()
        };
        (Duration::ZERO, 200, body)
    })
    .await;
    let mut state = state();
    state.client = Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
    let started = tokio::time::Instant::now();
    let mut keys = std::collections::VecDeque::from([
        (2100, KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)),
        (
            2150,
            KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
        ),
        (
            2200,
            KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
        ),
        (2250, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        (2300, KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL)),
        (3400, KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)),
    ]);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        state.run_loop(&mut terminal, || {
            Ok(keys
                .front()
                .filter(|(at, _)| started.elapsed().as_millis() >= *at)
                .copied()
                .and_then(|_| keys.pop_front())
                .map(|(_, key)| Event::Key(key)))
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        server
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|line| line.starts_with("POST "))
            .count(),
        1
    );
    assert_eq!(state.tab, Tab::Pipelines);
    assert!(state.progress.is_none());
    assert!(state.status.contains("started run"));
}

#[tokio::test]
async fn startup_waits_for_both_minimum_display_time_and_initial_reads() {
    use super::super::operations_test_server::OperationsTestServer;
    for (delay, probe_at, quit_at) in [(0, 500, 2100), (2600, 2100, 2800)] {
        let server = OperationsTestServer::start(move |request| {
            let duration = if request.starts_with("GET /pipelines ") {
                Duration::from_millis(delay)
            } else {
                Duration::ZERO
            };
            (duration, 200, "[]".into())
        })
        .await;
        let mut state = state();
        state.client =
            Client::with_credentials(StaticLocator::new(server.url.clone()), None).unwrap();
        let started = tokio::time::Instant::now();
        let mut keys = std::collections::VecDeque::from([
            (
                probe_at,
                KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL),
            ),
            (
                quit_at,
                KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
            ),
        ]);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        tokio::time::timeout(
            Duration::from_secs(4),
            state.run_loop(&mut terminal, || {
                Ok(keys
                    .front()
                    .filter(|(at, _)| started.elapsed().as_millis() >= *at)
                    .copied()
                    .and_then(|_| keys.pop_front())
                    .map(|(_, key)| Event::Key(key)))
            }),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(
            state.tab,
            Tab::Workflows,
            "navigation must not leave the splash before both startup gates"
        );
        assert!(state.source_updated.contains_key("Pipelines"));
    }
}

#[test]
fn ingress_detail_does_not_get_replaced_by_the_adapter_catalog() {
    let mut state = state();
    state.tab = Tab::Ingress;
    state.active_adapter = Some(uuid::Uuid::now_v7());
    assert!(state.is_detail());
    assert!(screen_text(&rendered(&state, 80, 24)).contains("Deliveries"));
    let menu = super::super::action::Action::contextual(&state);
    assert!(menu.iter().any(|action| action.label == "Attempts"));
    assert!(!menu.iter().any(|action| action.label == "Retry"));
}
