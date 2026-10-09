use super::{
    DashboardMode, HISTORY_CAPACITY, MetricHistory, StatusTone, SupervisorView, next_process_page,
    previous_process_page, process_page_position, render, status_tone,
};
use super::{ProcessSnapshot, StateSnapshot};
use ratatui::{Terminal, backend::TestBackend, style::Color};

fn process(name: &str, status: &str, restarts: u32) -> ProcessSnapshot {
    ProcessSnapshot {
        name: name.to_string(),
        status: status.to_string(),
        pid: Some(42),
        restarts,
        uptime_seconds: Some(75),
        last_exit_code: None,
        last_error: None,
        started_at: None,
        command: "runinator-worker".to_string(),
        cwd: "/tmp".to_string(),
        log_file: "/tmp/worker.log".to_string(),
    }
}

fn snapshot(processes: Vec<ProcessSnapshot>) -> StateSnapshot {
    StateSnapshot {
        supervisor_pid: 42,
        config_path: "runinator-supervisor.json".to_string(),
        started_at: "2026-08-25T12:00:00Z".to_string(),
        updated_at: "2026-08-25T12:00:01Z".to_string(),
        processes,
    }
}

#[test]
fn status_colours_treat_running_as_good_and_failed_as_bad() {
    assert_eq!(status_tone("running"), StatusTone::Good);
    assert_eq!(status_tone("backoff"), StatusTone::Attention);
    assert_eq!(status_tone("failed"), StatusTone::Bad);
    assert_eq!(status_tone("stopped"), StatusTone::Inactive);
    assert_eq!(status_tone("running").color(), Color::Green);
    assert_eq!(status_tone("failed").color(), Color::Red);
}

#[test]
fn metric_history_tracks_health_and_new_restart_events() {
    let mut history = MetricHistory::default();
    history.observe(&snapshot(vec![
        process("worker", "running", 2),
        process("waker", "failed", 1),
    ]));
    history.observe(&snapshot(vec![
        process("worker", "running", 3),
        process("waker", "running", 1),
    ]));

    assert_eq!(history.healthy_percent.back(), Some(&100));
    assert_eq!(history.restart_count(), 1);
}

#[test]
fn metric_history_keeps_only_the_latest_minute() {
    let mut history = MetricHistory::default();
    for restarts in 0..=HISTORY_CAPACITY as u32 {
        history.observe(&snapshot(vec![process("worker", "running", restarts)]));
    }

    assert_eq!(history.healthy_percent.len(), HISTORY_CAPACITY);
    assert_eq!(history.restart_events.len(), HISTORY_CAPACITY);
}

#[test]
fn process_navigation_moves_by_the_visible_page() {
    assert_eq!(previous_process_page(7, 5), 2);
    assert_eq!(previous_process_page(2, 5), 0);
    assert_eq!(next_process_page(2, 13, 5), 7);
    assert_eq!(next_process_page(11, 13, 5), 12);
    assert_eq!(process_page_position(7, 13, 5), (2, 3));
    assert_eq!(process_page_position(0, 0, 5), (1, 1));
}

#[test]
fn dashboard_renders_process_states_and_live_graphs() {
    let state = snapshot(vec![
        process("worker", "running", 0),
        process("waker", "failed", 1),
    ]);
    let mut history = MetricHistory::default();
    history.observe(&state);
    let mut terminal = Terminal::new(TestBackend::new(120, 28)).expect("test terminal builds");
    terminal
        .draw(|frame| {
            render(
                frame,
                Some(&state),
                None,
                &history,
                SupervisorView {
                    selected: 0,
                    mode: DashboardMode::Monitor,
                    process_page_rows: 10,
                    page: 0,
                    nav_focus: false,
                },
            );
        })
        .expect("dashboard renders");
    let buffer = terminal.backend().buffer().clone();
    let lines = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>();

    assert!(lines.iter().any(|line| line.contains("Health")));
    assert!(lines.iter().any(|line| line.contains("Restart events")));
    assert!(lines.iter().any(|line| line.contains("RUNNING")));
    assert!(lines.iter().any(|line| line.contains("FAILED")));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("RUNINATOR / SUPERVISOR"))
    );
    assert!(lines.iter().any(|line| line.contains("Started: unknown")));
    assert!(lines.iter().any(|line| line.contains("Restarts: 0")));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Log: /tmp/worker.log"))
    );
    assert!(lines.iter().any(|line| line.contains("Last error: none")));
}

#[test]
fn refresh_keeps_selected_process_by_name_and_clamps_removed_processes() {
    let names = vec!["worker".into(), "waker".into()];
    let reordered = snapshot(vec![
        process("broker", "running", 0),
        process("waker", "failed", 0),
        process("worker", "running", 0),
    ]);
    assert_eq!(super::retained_process_selection(&names, 0, &reordered), 2);
    let empty = snapshot(Vec::new());
    assert_eq!(super::retained_process_selection(&names, 1, &empty), 0);
}

#[test]
fn stale_snapshot_is_labelled_even_when_its_processes_were_running() {
    let state = snapshot(vec![process("worker", "running", 0)]);
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal
        .draw(|frame| {
            render(
                frame,
                Some(&state),
                Some("snapshot is stale"),
                &MetricHistory::default(),
                SupervisorView {
                    selected: 0,
                    mode: DashboardMode::Monitor,
                    process_page_rows: 5,
                    page: 0,
                    nav_focus: false,
                },
            )
        })
        .unwrap();
    let text = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(text.contains("STALE"));
    assert!(text.contains("snapshot is stale"));
}
