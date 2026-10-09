//! The supervisor's local terminal dashboard.
//!
//! This is deliberately a view over `state.json`, rather than a second supervision loop. The
//! daemon remains the sole writer of process state, which makes the same dashboard usable for an
//! attached `status --watch` client and for a foreground supervisor.

use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    io::{self, IsTerminal},
    path::Path,
    time::{Duration, Instant},
};

use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Sparkline, Table, TableState},
};

use crate::{shell, theme};
mod supervisor_view;
use runinator_platform::time::format_uptime;
use serde::{Deserialize, Serialize};
use supervisor_view::SupervisorView;

pub type DynError = Box<dyn std::error::Error + Send + Sync>;

fn read_snapshot(path: &Path) -> Result<StateSnapshot, DynError> {
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn retained_process_selection(previous: &[String], selected: usize, next: &StateSnapshot) -> usize {
    previous
        .get(selected)
        .and_then(|name| next.processes.iter().position(|item| &item.name == name))
        .unwrap_or(selected)
        .min(next.processes.len().saturating_sub(1))
}

/// State is sampled twice per second, so 120 samples makes the graph a one-minute window.
const HISTORY_CAPACITY: usize = 120;
const REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const FIXED_DASHBOARD_ROWS: u16 = 4 + 8;
const PROCESS_TABLE_CHROME_ROWS: u16 = 4;

mod dashboard_mode;
pub use self::dashboard_mode::DashboardMode;

mod dashboard_action;
pub use self::dashboard_action::DashboardAction;

/// An alternate-screen process monitor. It owns terminal restoration so a failed draw or read
/// cannot strand a shell in raw mode.
mod status_tone;
use self::status_tone::StatusTone;

fn status_tone(status: &str) -> StatusTone {
    match status {
        "running" => StatusTone::Good,
        "starting" | "backoff" | "stopping" => StatusTone::Attention,
        "stopped" | "exited" => StatusTone::Inactive,
        "failed" => StatusTone::Bad,
        _ => StatusTone::Bad,
    }
}

fn push_sample(samples: &mut VecDeque<u64>, sample: u64) {
    if samples.len() == HISTORY_CAPACITY {
        samples.pop_front();
    }
    samples.push_back(sample);
}

fn summarize(processes: &[ProcessSnapshot]) -> Summary {
    let mut summary = Summary::default();
    for process in processes {
        match status_tone(&process.status) {
            StatusTone::Good => summary.healthy += 1,
            StatusTone::Attention => summary.attention += 1,
            StatusTone::Bad => summary.bad += 1,
            StatusTone::Inactive => summary.inactive += 1,
        }
    }
    summary
}

const PAGES: [&str; 4] = ["Overview", "Processes", "Details", "Health"];

fn render(
    frame: &mut ratatui::Frame,
    snapshot: Option<&StateSnapshot>,
    warning: Option<&str>,
    history: &MetricHistory,
    view: SupervisorView,
) {
    shell::background(frame);
    let layout = shell::layout(frame.area(), view.page != 2);
    let summary = snapshot.map(|snapshot| summarize(&snapshot.processes));
    let mut subtitle = summary.map_or_else(
        || "Waiting for supervisor state".into(),
        |summary| {
            format!(
                "LOCAL SUPERVISOR | {} healthy | {} attention | {} failed | {} inactive",
                summary.healthy, summary.attention, summary.bad, summary.inactive
            )
        },
    );
    if warning.is_some() {
        subtitle = format!("STALE | {subtitle}");
    }
    shell::header(
        frame,
        layout.header,
        &format!(
            "RUNINATOR / SUPERVISOR / {}",
            PAGES[view.page].to_uppercase()
        ),
        &subtitle,
    );
    let mut navigation = vec![("MONITOR", false, true)];
    navigation.extend(
        PAGES
            .iter()
            .enumerate()
            .map(|(index, page)| (*page, index == view.page, false)),
    );
    shell::navigation(frame, layout.sidebar, &navigation, view.nav_focus);
    if view.nav_focus && layout.sidebar.width == 0 {
        shell::navigation(frame, layout.content, &navigation, true);
    } else {
        match view.page {
            0 => {
                let [metrics, processes] =
                    Layout::vertical([Constraint::Length(8), Constraint::Min(1)])
                        .areas(layout.content);
                render_metrics(frame, metrics, snapshot, history);
                render_processes(
                    frame,
                    processes,
                    snapshot,
                    view.selected,
                    view.process_page_rows,
                );
            }
            1 => render_processes(
                frame,
                layout.content,
                snapshot,
                view.selected,
                view.process_page_rows,
            ),
            2 => render_detail(frame, layout.content, snapshot, view.selected),
            _ => render_metrics(frame, layout.content, snapshot, history),
        }
        if layout.preview.width > 0 {
            render_detail(frame, layout.preview, snapshot, view.selected);
        }
    }
    let status = warning.unwrap_or(match view.mode {
        DashboardMode::Monitor => " Up/Down: select | PgUp/PgDn: page | Enter: details | q: detach",
        DashboardMode::ForegroundSupervisor => {
            " Up/Down: select | PgUp/PgDn: page | Enter: details | q: stop supervisor"
        }
    });
    shell::status(frame, layout.status, status);
    shell::commands(
        frame,
        layout.footer,
        &crate::command::monitor_commands(view.mode == DashboardMode::ForegroundSupervisor),
    );
}

fn render_metrics(
    frame: &mut ratatui::Frame,
    area: Rect,
    snapshot: Option<&StateSnapshot>,
    history: &MetricHistory,
) {
    let [health_area, restart_area] =
        Layout::horizontal([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)]).areas(area);
    let total = snapshot.map_or(0, |state| state.processes.len());
    let healthy = snapshot.map_or(0, |state| summarize(&state.processes).healthy);
    let health_color = if total > 0 && healthy == total {
        Color::Green
    } else if healthy > 0 {
        Color::Yellow
    } else {
        Color::Red
    };
    let health_values = history.healthy_percent.iter().copied().collect::<Vec<_>>();
    frame.render_widget(
        Sparkline::default()
            .data(&health_values)
            .max(100)
            .style(Style::new().fg(health_color))
            .block(
                Block::new()
                    .borders(Borders::ALL)
                    .border_style(theme::border(false))
                    .title_style(theme::heading())
                    .title(format!(
                        " Health · {healthy}/{total} running · last minute "
                    )),
            ),
        health_area,
    );

    let restart_count = history.restart_count();
    let restart_color = if restart_count > 0 {
        Color::Red
    } else {
        Color::Green
    };
    let restart_values = history.restart_events.iter().copied().collect::<Vec<_>>();
    frame.render_widget(
        Sparkline::default()
            .data(&restart_values)
            .style(Style::new().fg(restart_color))
            .block(
                Block::new()
                    .borders(Borders::ALL)
                    .title(format!(" Restart events · {restart_count} in this minute ")),
            ),
        restart_area,
    );
}

fn render_processes(
    frame: &mut ratatui::Frame,
    area: Rect,
    snapshot: Option<&StateSnapshot>,
    selected: usize,
    process_page_rows: usize,
) {
    let Some(snapshot) = snapshot else {
        frame.render_widget(
            Paragraph::new("No process data yet.").block(
                Block::new()
                    .borders(Borders::ALL)
                    .border_style(theme::border(false))
                    .title_style(theme::heading())
                    .title(" Processes "),
            ),
            area,
        );
        return;
    };

    let columns = if area.width >= 110 {
        7
    } else if area.width >= 64 {
        5
    } else {
        3
    };
    let names = [
        "Process", "State", "PID", "Uptime", "Restarts", "Exit", "Command",
    ];
    let header = Row::new(names[..columns].iter().copied())
        .style(theme::heading())
        .bottom_margin(1);
    let rows = snapshot.processes.iter().map(|p| process_row(p, columns));
    let (page, page_count) =
        process_page_position(selected, snapshot.processes.len(), process_page_rows);
    let widths = [
        Constraint::Min(12),
        Constraint::Length(12),
        Constraint::Length(7),
        Constraint::Length(9),
        Constraint::Length(8),
        Constraint::Length(5),
        Constraint::Min(16),
    ];
    let table = Table::new(rows, widths[..columns].iter().copied())
        .header(header)
        .block(
            Block::new()
                .borders(Borders::ALL)
                .border_style(theme::border(false))
                .title_style(theme::heading())
                .title(format!(
                    " Processes · {} managed · page {page}/{page_count} ",
                    snapshot.processes.len(),
                )),
        )
        .row_highlight_style(theme::selected())
        .highlight_symbol("› ");

    let mut state = TableState::default();
    if !snapshot.processes.is_empty() {
        state.select(Some(selected.min(snapshot.processes.len() - 1)));
    }
    frame.render_stateful_widget(table, area, &mut state);
}

fn process_row(process: &ProcessSnapshot, columns: usize) -> Row<'_> {
    let tone = status_tone(&process.status);
    let state = Line::from(vec![
        Span::styled(
            format!("{} ", tone.marker()),
            Style::new().fg(tone.color()).bold(),
        ),
        Span::styled(
            process.status.to_ascii_uppercase(),
            Style::new().fg(tone.color()).bold(),
        ),
    ]);
    let mut cells = vec![
        Cell::from(process.name.as_str()),
        Cell::from(state),
        Cell::from(
            process
                .pid
                .map(|pid| pid.to_string())
                .unwrap_or_else(|| "-".to_string()),
        ),
        Cell::from(
            process
                .uptime_seconds
                .map(format_uptime)
                .unwrap_or_else(|| "-".to_string()),
        ),
        Cell::from(process.restarts.to_string()),
        Cell::from(
            process
                .last_exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "-".to_string()),
        ),
        Cell::from(process.command.as_str()),
    ];
    cells.truncate(columns);
    Row::new(cells)
}

fn render_detail(
    frame: &mut ratatui::Frame,
    area: Rect,
    snapshot: Option<&StateSnapshot>,
    selected: usize,
) {
    let process = snapshot.and_then(|state| state.processes.get(selected));
    let (title, lines) = match process {
        Some(process) => (
            format!(" {} ", process.name),
            vec![
                Line::from(vec![
                    Span::styled("Command: ", Style::new().fg(theme::AMBER)),
                    Span::raw(&process.command),
                ]),
                Line::from(vec![
                    Span::styled("Working directory: ", Style::new().fg(theme::AMBER)),
                    Span::raw(&process.cwd),
                ]),
                Line::from(format!(
                    "Started: {}",
                    process.started_at.as_deref().unwrap_or("unknown")
                )),
                Line::from(format!(
                    "Restarts: {} · last exit: {}",
                    process.restarts,
                    process
                        .last_exit_code
                        .map_or_else(|| "-".into(), |code| code.to_string())
                )),
                Line::from(format!("Log: {}", process.log_file)),
                Line::styled(
                    format!(
                        "Last error: {}",
                        process.last_error.as_deref().unwrap_or("none")
                    ),
                    Style::new().fg(if process.last_error.is_some() {
                        Color::Red
                    } else {
                        Color::DarkGray
                    }),
                ),
            ],
        ),
        None => (
            " Process details ".to_string(),
            vec![Line::styled(
                "Use ↑/↓ to inspect a managed process once one is available.",
                theme::base().fg(theme::MUTED),
            )],
        ),
    };
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::new()
                .borders(Borders::ALL)
                .border_style(theme::border(false))
                .title_style(theme::heading())
                .title(title),
        ),
        area,
    );
}

fn visible_process_rows(frame_height: u16) -> usize {
    usize::from(
        frame_height
            .saturating_sub(FIXED_DASHBOARD_ROWS + PROCESS_TABLE_CHROME_ROWS)
            .max(1),
    )
}

fn previous_process_page(selected: usize, process_page_rows: usize) -> usize {
    selected.saturating_sub(process_page_rows.max(1))
}

fn next_process_page(selected: usize, process_count: usize, process_page_rows: usize) -> usize {
    selected
        .saturating_add(process_page_rows.max(1))
        .min(process_count.saturating_sub(1))
}

fn process_page_position(
    selected: usize,
    process_count: usize,
    process_page_rows: usize,
) -> (usize, usize) {
    let process_page_rows = process_page_rows.max(1);
    let page_count = (process_count / process_page_rows
        + usize::from(!process_count.is_multiple_of(process_page_rows)))
    .max(1);
    let page =
        (selected.min(process_count.saturating_sub(1)) / process_page_rows + 1).min(page_count);
    (page, page_count)
}

#[cfg(test)]
#[path = "supervisor_tests.rs"]
mod tests;

mod state_snapshot;
pub use state_snapshot::StateSnapshot;

mod process_snapshot;
pub use process_snapshot::ProcessSnapshot;

mod supervisor_tui;
pub use supervisor_tui::SupervisorTui;

mod metric_history;
use metric_history::MetricHistory;

mod summary;
use summary::Summary;
