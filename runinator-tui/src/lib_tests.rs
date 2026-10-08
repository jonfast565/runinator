use super::{
    ComponentSnapshot, Dashboard, DashboardSnapshot, RESOURCE_HISTORY_CAPACITY, ResourceHistory,
    RuntimePage, RuntimeView, component_page_capacity, component_page_count,
    dashboard_component_page_capacity, format_bytes, format_duration, memory_graph_title,
    percent_graph_title, push_history, rate_graph_title, render,
};
use ratatui::{Terminal, backend::TestBackend};
use std::{collections::BTreeMap, time::Duration};

#[test]
fn duration_formatter_keeps_the_dashboard_scannable() {
    assert_eq!(format_duration(Duration::from_secs(125)), "2m 05s");
}

#[test]
fn resource_history_retains_the_latest_minute() {
    let mut history = Vec::new();
    for value in 0..=RESOURCE_HISTORY_CAPACITY as u64 {
        push_history(&mut history, value);
    }

    assert_eq!(history.len(), RESOURCE_HISTORY_CAPACITY);
    assert_eq!(history.first(), Some(&1));
    assert_eq!(history.last(), Some(&(RESOURCE_HISTORY_CAPACITY as u64)));
}

#[test]
fn component_pages_follow_the_available_card_height() {
    assert_eq!(component_page_capacity(6), 1);
    assert_eq!(component_page_capacity(18), 3);
    assert_eq!(dashboard_component_page_capacity(28), 1);
    assert_eq!(component_page_count(7, 3), 3);
    assert_eq!(component_page_count(0, 3), 1);
}

#[test]
fn graph_titles_include_the_latest_cpu_ram_and_network_values() {
    let history = ResourceHistory {
        host_memory: vec![42],
        host_memory_used: 3 * 1024 * 1024 * 1024,
        host_memory_total: 8 * 1024 * 1024 * 1024,
        ..ResourceHistory::default()
    };

    assert_eq!(
        percent_graph_title("Host CPU", &[17]),
        "Host CPU · 17% · 60 sec"
    );
    assert_eq!(
        memory_graph_title(&history),
        "Host RAM · 3.0 GiB/8.0 GiB · 42% · 60 sec"
    );
    assert_eq!(
        rate_graph_title("Network in", &[1536]),
        "Network in · 1.5 KiB/s · 60 sec"
    );
    assert_eq!(format_bytes(0), "0 B");
}

#[test]
fn dashboard_renders_the_selected_component_page_and_live_graph_values() {
    let component = |name| ComponentSnapshot {
        name,
        details: Vec::new(),
        activity: "waiting".to_string(),
        activity_age: Duration::ZERO,
        expected_remaining: None,
        counters: BTreeMap::new(),
        gauges: BTreeMap::new(),
    };
    let snapshot = DashboardSnapshot {
        title: crate::identity::title(None, "Runtime"),
        uptime: Duration::ZERO,
        components: vec![component("engine"), component("worker")],
        logs: Vec::new(),
    };
    let history = ResourceHistory {
        host_cpu: vec![17],
        host_memory: vec![42],
        host_memory_used: 3 * 1024 * 1024 * 1024,
        host_memory_total: 8 * 1024 * 1024 * 1024,
        network_rx: vec![1536],
        ..ResourceHistory::default()
    };
    let mut terminal = Terminal::new(TestBackend::new(120, 28)).expect("test terminal builds");
    terminal
        .draw(|frame| {
            render(
                frame,
                &snapshot,
                &history,
                RuntimeView {
                    nav_focus: false,
                    page: RuntimePage::Overview,
                    component_page: 1,
                    selected_component: 0,
                    log_scroll: 0,
                    detail_scroll: 0,
                },
            )
        })
        .expect("dashboard renders");
    let buffer = terminal.backend().buffer();
    let lines = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>();

    assert!(lines.iter().any(|line| line.contains("Host CPU · 17%")));
    assert!(lines.iter().any(|line| line.contains("Host RAM · 3.0 GiB")));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Network in · 1.5 KiB/s"))
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("worker · 2 of 2 · page 2/2"))
    );
}

#[test]
fn detail_pages_render_on_a_short_terminal() {
    let snapshot = DashboardSnapshot {
        title: crate::identity::title(None, "Desktop Agent"),
        uptime: Duration::from_secs(10),
        components: vec![ComponentSnapshot {
            name: "execution profiles",
            details: vec![
                "Selected 1/1: local credentials".into(),
                "a approve · r revoke".into(),
            ],
            activity: "approval required".into(),
            activity_age: Duration::from_secs(2),
            expected_remaining: None,
            counters: BTreeMap::new(),
            gauges: BTreeMap::new(),
        }],
        logs: Vec::new(),
    };
    let history = ResourceHistory {
        host_cpu: vec![24],
        ..ResourceHistory::default()
    };
    for page in [
        RuntimePage::Components,
        RuntimePage::Resources,
        RuntimePage::Logs,
        RuntimePage::Profiles,
    ] {
        let mut terminal = Terminal::new(TestBackend::new(50, 14)).unwrap();
        terminal
            .draw(|frame| {
                render(
                    frame,
                    &snapshot,
                    &history,
                    RuntimeView {
                        nav_focus: false,
                        page,
                        component_page: 0,
                        selected_component: 0,
                        log_scroll: 0,
                        detail_scroll: 0,
                    },
                )
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let text = (0..buffer.area.height)
            .map(|row| {
                (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            text.to_uppercase().contains(&page.name().to_uppercase()),
            "{page:?}: {text}"
        );
    }
}

#[test]
fn dashboard_retains_current_work_and_metrics() {
    let dashboard = Dashboard::default();
    dashboard.register("worker", ["relay transport".to_string()]);
    dashboard.activity(
        "worker",
        "executing std.echo".to_string(),
        Some(Duration::from_secs(10)),
    );
    dashboard.counter("worker", "effects received", 1);
    dashboard.gauge_increment("worker", "effects in flight", 1);

    let mut snapshot = dashboard.snapshot();
    let worker = snapshot.components.pop().unwrap();
    assert_eq!(worker.name, "worker");
    assert_eq!(worker.activity, "executing std.echo");
    assert_eq!(worker.counters["effects received"], 1);
    assert_eq!(worker.gauges["effects in flight"], 1);
    assert!(worker.expected_remaining.is_some());
}

#[test]
fn dashboard_retains_bounded_log_history() {
    let dashboard = Dashboard::default();
    for line in ["one", "two", "three", "four"] {
        dashboard.log_line(line.to_string());
    }

    assert_eq!(
        dashboard
            .snapshot()
            .logs
            .iter()
            .map(|line| line.plain.as_str())
            .collect::<Vec<_>>(),
        ["one", "two", "three", "four"]
    );
}

#[test]
fn nested_terminal_sessions_are_rejected_and_the_claim_is_released() {
    let first = super::claim_terminal().expect("first terminal claim");
    assert!(super::claim_terminal().is_err());
    drop(first);
    assert!(super::claim_terminal().is_ok());
}
