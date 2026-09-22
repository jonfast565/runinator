use super::*;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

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
    assert!(screen.contains("Runinator (Unknown) - Operations"));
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
    assert_eq!(state.filtered_runs().len(), 2);
    state
        .handle_input(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE))
        .await
        .expect("history toggle");
    assert_eq!(state.filtered_runs().len(), 3);
    state
        .handle_input(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT))
        .await
        .expect("previous tab");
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
