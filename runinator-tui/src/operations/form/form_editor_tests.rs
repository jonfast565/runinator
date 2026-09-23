use super::*;
use ratatui::{Terminal, backend::TestBackend};
use runinator_models::{
    types::{RuninatorField, RuninatorType},
    workflows::{WorkflowDefinition, WorkflowGraph, WorkflowTrigger, WorkflowTriggerKind},
};
use uuid::Uuid;

#[test]
fn workflow_form_keeps_fields_visible_and_focuses_invalid_input() {
    let workflow = WorkflowDefinition {
        id: Some(Uuid::now_v7()),
        name: "guided".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: RuninatorType::typed_structure([(
            "enabled",
            RuninatorField::required(RuninatorType::Boolean),
        )]),
        output_type: RuninatorType::Any,
        definition: WorkflowGraph::default(),
        created_at: None,
        updated_at: None,
    };
    let mut editor = FormEditor::workflow(LaunchForm::new(&workflow).unwrap());
    assert_eq!(editor.fields.len(), 2);
    editor.move_next();
    editor.move_next();
    assert!(editor.submit().err().unwrap().contains("required"));
    assert_eq!(editor.selected, 1);
    editor.toggle_boolean();
    let FormSubmission::Workflow(form) = editor.submit().unwrap() else {
        panic!("workflow submission expected");
    };
    let (_, value, _) = form.finish().unwrap();
    assert_eq!(value["enabled"], Value::Bool(true));

    let mut terminal = Terminal::new(TestBackend::new(38, 9)).unwrap();
    terminal
        .draw(|frame| editor.draw(frame, frame.area()))
        .unwrap();
    let screen = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(screen.contains("enabled"));
    assert!(screen.contains("Submit"));
}

#[test]
fn schedule_edit_preserves_cron_and_timezone_and_validates_both() {
    let trigger = WorkflowTrigger {
        id: Some(Uuid::now_v7()),
        workflow_id: Uuid::now_v7(),
        kind: WorkflowTriggerKind::Cron,
        enabled: true,
        configuration: serde_json::json!({"schedule": {"recurrence": {"kind": "cron", "expression": "0 * * * *"}, "timezone": "America/New_York", "duration_seconds": 0}}).into(),
        next_execution: None,
        blackout_start: None,
        blackout_end: None,
        metadata: serde_json::json!({}).into(),
        created_at: None,
        updated_at: None,
    };
    let mut editor = FormEditor::schedule(Some(ScheduleEntry::Workflow(trigger)));
    assert_eq!(editor.fields[0].value, "0 * * * *");
    assert_eq!(editor.fields[1].value, "America/New_York");
    editor.fields[1].value = "bad/zone".into();
    assert!(editor.submit().err().unwrap().contains("timezone"));
    assert_eq!(editor.selected, 1);
    editor.fields[1].value = "UTC".into();
    let FormSubmission::Schedule {
        expression,
        timezone,
        ..
    } = editor.submit().unwrap()
    else {
        panic!("schedule submission expected");
    };
    assert_eq!(expression, "0 * * * *");
    assert_eq!(timezone, "UTC");
}

#[test]
fn form_mouse_selection_and_cancel_use_the_drawn_field_window() {
    use ratatui::{
        crossterm::event::KeyCode,
        layout::{Position, Rect},
    };
    let mut form = FormEditor::schedule(None);
    let area = Rect::new(18, 2, 62, 20);
    form.click(Position::new(20, 5), area);
    assert_eq!(form.selected, 1);
    assert!(form.submit().is_err());
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| form.draw(frame, area)).unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(text.contains("choose a workflow"));
    let cancel = form.click(Position::new(34, 20), area).unwrap();
    assert_eq!(cancel.code, KeyCode::Esc);
}
