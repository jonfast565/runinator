//! A small in-process runtime dashboard shared by the local Runinator binaries.
//!
//! This is intentionally separate from OTEL and Prometheus: those transports are for collecting
//! history outside the process, while this surface is a zero-setup answer to "what is this local
//! process doing right now?". Instrumentation remains a no-op unless a binary was started with
//! `--tui` on an interactive terminal.

use std::{
    collections::{BTreeMap, VecDeque},
    io::{self, IsTerminal, Write},
    sync::{
        Arc, Mutex, OnceLock, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Sparkline, Wrap},
};
use tracing_subscriber::fmt::MakeWriter;

use runinator_observability::resource_telemetry::TelemetryCollector;
use runinator_platform::time::format_duration;

mod ansi;
mod capture;
mod command;
pub mod console;
pub mod identity;
pub mod operations;
mod runtime_page;
mod runtime_view;
mod screen_layout;
mod shell;
mod splash;
pub mod supervisor;
mod theme;
use runtime_page::RuntimePage;
use runtime_view::RuntimeView;

use ansi::{AnsiParser, StyledLine};

static DASHBOARD: OnceLock<Arc<Dashboard>> = OnceLock::new();
static TERMINAL_ACTIVE: AtomicBool = AtomicBool::new(false);

fn claim_terminal() -> io::Result<TerminalClaim> {
    TERMINAL_ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| TerminalClaim)
        .map_err(|_| io::Error::other("a Runinator full-screen terminal is already active"))
}

/// The compact overview reserves exactly three rows for recent events; the Logs page retains the
/// bounded history without crowding runtime status on a normal terminal.
const OVERVIEW_LOG_LINES: usize = 3;
const LOG_HISTORY_CAPACITY: usize = 200;
/// Keep enough points for one minute of once-per-second resource samples. This is intentionally
/// local to the dashboard: durable, cross-replica history remains the job of heartbeats and OTEL.
const RESOURCE_HISTORY_CAPACITY: usize = 60;
const RESOURCE_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
/// A component card needs enough room for its title, details, activity, and metrics. More cards
/// than this fit in the available space are shown on adjacent pages instead of being squeezed down
/// to zero-height rectangles by the layout engine.
const COMPONENT_MIN_HEIGHT: u16 = 6;
const DASHBOARD_FIXED_HEIGHT: u16 = 3 + 4 + 4 + (OVERVIEW_LOG_LINES as u16 + 2) + 1;

/// Configure terminal-safe logging and return whether the interactive dashboard can be started.
/// A `--tui` invocation in a pipe or supervisor daemon deliberately falls back to ordinary logs.
pub fn prepare(enabled: bool) -> bool {
    if !enabled {
        return false;
    }
    if !io::stdout().is_terminal() {
        eprintln!("--tui needs an interactive terminal; continuing with normal logging.");
        return false;
    }
    // Safety: this executes before ProcessResources installs the tracing subscriber, and only
    // tells that logger to keep stdout clear for the alternate-screen dashboard.
    unsafe {
        std::env::set_var("RUNINATOR_TUI", "1");
    }
    // Install before the process logger so early startup diagnostics are eligible for the rolling
    // log pane; later callers of `install` receive this same shared state.
    let _ = install();
    runinator_observability::tui_log::install_sink(log_line);
    true
}

/// Install (or retrieve) the process-local dashboard state.
pub fn install() -> Arc<Dashboard> {
    DASHBOARD
        .get_or_init(|| Arc::new(Dashboard::default()))
        .clone()
}

fn current() -> Option<&'static Arc<Dashboard>> {
    DASHBOARD.get()
}

/// Whether this process has prepared the optional interactive dashboard.
pub fn is_active() -> bool {
    current().is_some()
}

/// Append a formatted runtime event to the bottom log pane. This is deliberately a no-op outside
/// TUI mode, so callers can leave the tracing layer installed without imposing a dashboard cost on
/// ordinary service processes.
pub fn log_line(line: impl Into<String>) {
    if let Some(dashboard) = current() {
        dashboard.log_line(line.into());
    }
}

/// Describe a participating component once it has been configured.
pub fn register(component: &'static str, details: impl IntoIterator<Item = String>) {
    let Some(dashboard) = current() else {
        return;
    };
    dashboard.register(component, details);
}

/// Set the active operating profile and the product hosted by this terminal.
pub fn identify(
    profile: Option<runinator_models::operating_profile::OperatingProfile>,
    product: &str,
) {
    if let Some(dashboard) = current() {
        dashboard.identify(profile, product);
    }
}

/// Set the most recent unit of work. `expected` is a deadline/ETA, not a promise of completion.
pub fn activity(component: &'static str, what: impl Into<String>, expected: Option<Duration>) {
    if let Some(dashboard) = current() {
        dashboard.activity(component, what.into(), expected);
    }
}

/// Add a monotonically increasing work or transport counter.
pub fn counter(component: &'static str, name: &'static str, amount: u64) {
    if let Some(dashboard) = current() {
        dashboard.counter(component, name, amount);
    }
}

/// Set an instantaneous work or transport gauge.
pub fn gauge(component: &'static str, name: &'static str, value: i64) {
    if let Some(dashboard) = current() {
        dashboard.gauge(component, name, value);
    }
}

/// Adjust an instantaneous gauge while preserving the current value. Suitable for small local
/// concurrency counts such as in-flight effects and HTTP requests.
pub fn gauge_increment(component: &'static str, name: &'static str, amount: i64) {
    if let Some(dashboard) = current() {
        dashboard.gauge_increment(component, name, amount);
    }
}

/// Start the shared dashboard. `q`, `Esc`, or Ctrl-C requests the normal graceful shutdown path.
pub fn spawn(
    dashboard: Arc<Dashboard>,
    is_shutdown: impl Fn() -> bool + Send + Sync + 'static,
    request_shutdown: impl Fn() + Send + Sync + 'static,
) -> thread::JoinHandle<()> {
    spawn_with_key_handler(dashboard, is_shutdown, request_shutdown, |_| false)
}

/// start the shared dashboard with a host-defined handler for unmodified character keys. Returning
/// `true` consumes the key; the built-in paging and shutdown bindings continue to work otherwise.
pub fn spawn_with_key_handler(
    dashboard: Arc<Dashboard>,
    is_shutdown: impl Fn() -> bool + Send + Sync + 'static,
    request_shutdown: impl Fn() + Send + Sync + 'static,
    handle_key: impl Fn(char) -> bool + Send + Sync + 'static,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let _ = run(
            dashboard,
            Arc::new(is_shutdown),
            Arc::new(request_shutdown),
            Arc::new(handle_key),
        );
    })
}

fn push_history(history: &mut Vec<u64>, value: u64) {
    if history.len() == RESOURCE_HISTORY_CAPACITY {
        history.remove(0);
    }
    history.push(value);
}

fn percent(value: f32) -> u64 {
    value.clamp(0.0, u64::MAX as f32) as u64
}

fn rate(value: f64) -> u64 {
    if value.is_finite() {
        value.clamp(0.0, u64::MAX as f64) as u64
    } else {
        0
    }
}

fn run(
    dashboard: Arc<Dashboard>,
    is_shutdown: Arc<dyn Fn() -> bool + Send + Sync>,
    request_shutdown: Arc<dyn Fn() + Send + Sync>,
    handle_key: Arc<dyn Fn(char) -> bool + Send + Sync>,
) -> io::Result<()> {
    let _terminal_claim = claim_terminal()?;
    // `setup_logger` moves tracing into the dashboard while TUI mode is active, but that cannot
    // constrain a dependency that writes directly to stdout or stderr. Take both streams into the
    // rolling log before entering the alternate screen; the returned screen handle stays pointed
    // at the real terminal, so ratatui is the only writer that can paint it.
    let (mut capture, screen) = capture::Capture::install(dashboard.clone())?;
    let backend = CrosstermBackend::new(screen);
    let mut terminal = Terminal::new(backend)?;
    let collector = TelemetryCollector::new();
    let mut resources = collector.sample();
    let mut resource_history = ResourceHistory::default();
    resource_history.push(&resources);
    let mut component_page = 0;
    let mut page = RuntimePage::Overview;
    let mut nav_focus = false;
    let mut selected_component = 0;
    let mut log_scroll = 0;
    let mut detail_scroll = 0;
    let mut next_resource_sample = Instant::now() + RESOURCE_SAMPLE_INTERVAL;
    let mut raw = false;
    let mut alternate_screen = false;

    let result = (|| {
        enable_raw_mode()?;
        raw = true;
        execute!(
            terminal.backend_mut(),
            EnterAlternateScreen,
            event::EnableMouseCapture
        )?;
        alternate_screen = true;

        splash::show(&mut terminal)?;

        while !(is_shutdown)() {
            if Instant::now() >= next_resource_sample {
                resources = collector.sample();
                resource_history.push(&resources);
                next_resource_sample = Instant::now() + RESOURCE_SAMPLE_INTERVAL;
            }
            let snapshot = dashboard.snapshot();
            let has_profiles = snapshot
                .components
                .iter()
                .any(|component| component.name == "execution profiles");
            if !has_profiles && page == RuntimePage::Profiles {
                page = RuntimePage::Overview;
            }
            let page_count = component_page_count(
                snapshot.components.len(),
                dashboard_component_page_capacity(terminal.size()?.height),
            );
            component_page = component_page.min(page_count.saturating_sub(1));
            selected_component =
                selected_component.min(snapshot.components.len().saturating_sub(1));
            log_scroll = log_scroll.min(snapshot.logs.len().saturating_sub(1));
            terminal.draw(|frame| {
                render(
                    frame,
                    &snapshot,
                    &resource_history,
                    RuntimeView {
                        nav_focus,
                        page,
                        component_page,
                        selected_component,
                        log_scroll,
                        detail_scroll,
                    },
                )
            })?;
            if !event::poll(Duration::from_millis(250))? {
                continue;
            }
            let size = terminal.size()?;
            let area = ratatui::layout::Rect::new(0, 0, size.width, size.height);
            let layout = shell::layout(area, false);
            let key = match event::read()? {
                Event::Key(key) => key,
                Event::Mouse(mouse) => {
                    use event::{KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
                    let point = ratatui::layout::Position::new(mouse.column, mouse.row);
                    let navigation = if nav_focus && layout.sidebar.width == 0 {
                        layout.content
                    } else {
                        layout.sidebar
                    };
                    if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                        && navigation.contains(point)
                    {
                        if let Some(index) = mouse.row.checked_sub(navigation.y + 2)
                            && let Some(next) = runtime_pages(&snapshot).get(index as usize)
                        {
                            page = *next;
                            nav_focus = true;
                        }
                        continue;
                    }
                    if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                        match shell::command_at(
                            layout.footer,
                            &command::monitor_commands(true),
                            point,
                        ) {
                            Some(key) => key,
                            None => {
                                nav_focus = false;
                                continue;
                            }
                        }
                    } else if matches!(
                        mouse.kind,
                        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                    ) {
                        nav_focus = navigation.contains(point);
                        KeyEvent::new(
                            if mouse.kind == MouseEventKind::ScrollUp {
                                KeyCode::Up
                            } else {
                                KeyCode::Down
                            },
                            KeyModifiers::NONE,
                        )
                    } else {
                        continue;
                    }
                }
                _ => continue,
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if matches!(key.code, KeyCode::Tab | KeyCode::BackTab | KeyCode::F(4)) {
                nav_focus = !nav_focus;
                continue;
            }
            if nav_focus {
                match key.code {
                    KeyCode::Down | KeyCode::Char('j') => {
                        page = page.next(has_profiles);
                        continue;
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        page = page.previous(has_profiles);
                        continue;
                    }
                    KeyCode::Enter | KeyCode::Esc => {
                        nav_focus = false;
                        continue;
                    }
                    _ => {}
                }
            }
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => {
                    (request_shutdown)();
                    break;
                }
                KeyCode::Char('c') if key.modifiers.contains(event::KeyModifiers::CONTROL) => {
                    (request_shutdown)();
                    break;
                }
                KeyCode::Right => {
                    page = page.next(has_profiles);
                    detail_scroll = 0;
                }
                KeyCode::Left => {
                    page = page.previous(has_profiles);
                    detail_scroll = 0;
                }
                KeyCode::Up | KeyCode::Char('k') => match page {
                    RuntimePage::Overview => component_page = component_page.saturating_sub(1),
                    RuntimePage::Components => {
                        selected_component = selected_component.saturating_sub(1);
                        detail_scroll = 0;
                    }
                    RuntimePage::Logs => {
                        log_scroll = log_scroll
                            .saturating_add(1)
                            .min(snapshot.logs.len().saturating_sub(1))
                    }
                    RuntimePage::Profiles => detail_scroll = detail_scroll.saturating_sub(1),
                    _ => {}
                },
                KeyCode::Down | KeyCode::Char('j') => match page {
                    RuntimePage::Overview => {
                        component_page = (component_page + 1).min(page_count.saturating_sub(1))
                    }
                    RuntimePage::Components => {
                        selected_component = (selected_component + 1)
                            .min(snapshot.components.len().saturating_sub(1));
                        detail_scroll = 0;
                    }
                    RuntimePage::Logs => log_scroll = log_scroll.saturating_sub(1),
                    RuntimePage::Profiles => detail_scroll = detail_scroll.saturating_add(1),
                    _ => {}
                },
                KeyCode::Char('f') if page == RuntimePage::Logs => log_scroll = 0,
                KeyCode::PageUp
                    if matches!(page, RuntimePage::Components | RuntimePage::Profiles) =>
                {
                    detail_scroll = detail_scroll.saturating_sub(5)
                }
                KeyCode::PageDown
                    if matches!(page, RuntimePage::Components | RuntimePage::Profiles) =>
                {
                    detail_scroll = detail_scroll.saturating_add(5)
                }
                KeyCode::Char(character)
                    if !key.modifiers.contains(event::KeyModifiers::CONTROL) =>
                {
                    let _ = handle_key(character);
                }
                _ => {}
            }
        }

        Ok(())
    })();

    // Do this on every exit path. In particular, a terminal read/draw error must not strand the
    // user in raw mode, nor may stdout be restored before the alternate screen has gone away.
    let cleanup = leave(&mut terminal, raw, alternate_screen);
    drop(terminal);
    capture.restore();
    result.and(cleanup)
}

fn leave(
    terminal: &mut Terminal<CrosstermBackend<capture::Screen>>,
    raw: bool,
    alternate_screen: bool,
) -> io::Result<()> {
    let mut result = Ok(());
    if alternate_screen {
        result = execute!(
            terminal.backend_mut(),
            event::DisableMouseCapture,
            LeaveAlternateScreen
        );
    }
    if raw
        && let Err(error) = disable_raw_mode()
        && result.is_ok()
    {
        result = Err(error);
    }
    if let Err(error) = terminal.show_cursor()
        && result.is_ok()
    {
        result = Err(error);
    }
    result
}

fn runtime_pages(snapshot: &DashboardSnapshot) -> Vec<RuntimePage> {
    let mut pages = RuntimePage::COMMON.to_vec();
    if snapshot
        .components
        .iter()
        .any(|component| component.name == "execution profiles")
    {
        pages.push(RuntimePage::Profiles);
    }
    pages
}

fn render(
    frame: &mut ratatui::Frame,
    snapshot: &DashboardSnapshot,
    resources: &ResourceHistory,
    view: RuntimeView,
) {
    shell::background(frame);
    let layout = shell::layout(frame.area(), false);
    shell::header(
        frame,
        layout.header,
        &format!(
            "{} / {}",
            snapshot.title.to_uppercase(),
            view.page.name().to_uppercase()
        ),
        &format!(
            "LOCAL RUNTIME | up {} | LIVE",
            format_duration(snapshot.uptime)
        ),
    );
    let pages = runtime_pages(snapshot);
    let mut navigation = vec![("MONITOR", false, true)];
    navigation.extend(
        pages
            .iter()
            .map(|page| (page.name(), *page == view.page, false)),
    );
    shell::navigation(frame, layout.sidebar, &navigation, view.nav_focus);
    if view.nav_focus && layout.sidebar.width == 0 {
        shell::navigation(frame, layout.content, &navigation, true);
    } else {
        match view.page {
            RuntimePage::Overview => render_overview(
                frame,
                snapshot,
                resources,
                view.component_page,
                layout.content,
            ),
            RuntimePage::Components => render_component_detail(
                frame,
                layout.content,
                snapshot,
                view.selected_component,
                view.detail_scroll,
            ),
            RuntimePage::Resources => render_resource_detail(frame, layout.content, resources),
            RuntimePage::Logs => {
                render_log_detail(frame, layout.content, snapshot, view.log_scroll)
            }
            RuntimePage::Profiles => {
                render_profile_detail(frame, layout.content, snapshot, view.detail_scroll)
            }
        }
    }
    let status = match view.page {
        RuntimePage::Overview => " Up/Down: component pages | resource samples every second",
        RuntimePage::Components => " Up/Down: select | PgUp/PgDn: details",
        RuntimePage::Logs => " Up/Down: scroll | f: follow",
        RuntimePage::Profiles => " [/]: select | a: approve | A: all | r: revoke | Up/Down: scroll",
        RuntimePage::Resources => " CPU / memory / network / disk | samples every second",
    };
    shell::status(frame, layout.status, status);
    shell::commands(frame, layout.footer, &command::monitor_commands(true));
}

fn render_overview(
    frame: &mut ratatui::Frame,
    snapshot: &DashboardSnapshot,
    resource_history: &ResourceHistory,
    component_page: usize,
    area: ratatui::layout::Rect,
) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(4),
            // Let components take whatever remains. The fixed rolling-log pane below stays at the
            // bottom even on a short terminal, which is more useful during a failure than unused
            // whitespace or a truncated footer.
            Constraint::Min(0),
            Constraint::Length(OVERVIEW_LOG_LINES as u16 + 2),
        ])
        .split(area);

    let top_resource_graphs = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 3); 3])
        .split(layout[0]);
    render_sparkline(
        frame,
        top_resource_graphs[0],
        percent_graph_title("Host CPU", &resource_history.host_cpu),
        &resource_history.host_cpu,
        Some(100),
        theme::AMBER,
    );
    render_sparkline(
        frame,
        top_resource_graphs[1],
        memory_graph_title(resource_history),
        &resource_history.host_memory,
        Some(100),
        Color::Magenta,
    );
    render_sparkline(
        frame,
        top_resource_graphs[2],
        percent_graph_title("Process CPU", &resource_history.process_cpu),
        &resource_history.process_cpu,
        None,
        Color::Yellow,
    );

    let bottom_resource_graphs = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 3); 3])
        .split(layout[1]);
    render_sparkline(
        frame,
        bottom_resource_graphs[0],
        rate_graph_title("Network in", &resource_history.network_rx),
        &resource_history.network_rx,
        None,
        Color::Green,
    );
    render_sparkline(
        frame,
        bottom_resource_graphs[1],
        rate_graph_title("Network out", &resource_history.network_tx),
        &resource_history.network_tx,
        None,
        Color::Red,
    );
    render_sparkline(
        frame,
        bottom_resource_graphs[2],
        rate_graph_title("Disk I/O", &resource_history.disk_io),
        &resource_history.disk_io,
        None,
        Color::LightBlue,
    );

    let components_per_page = component_page_capacity(layout[2].height);
    let page_count = component_page_count(snapshot.components.len(), components_per_page);
    let component_page = component_page.min(page_count.saturating_sub(1));
    let first_component = component_page * components_per_page;
    let last_component = (first_component + components_per_page).min(snapshot.components.len());
    let visible_components = &snapshot.components[first_component..last_component];
    if visible_components.is_empty() {
        frame.render_widget(
            Paragraph::new("No runtime components have registered yet.").block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme::border(false))
                    .title_style(theme::heading())
                    .title(" Components "),
            ),
            layout[2],
        );
    } else {
        let component_constraints = visible_components
            .iter()
            .map(|_| Constraint::Ratio(1, visible_components.len() as u32))
            .collect::<Vec<_>>();
        let components = Layout::default()
            .direction(Direction::Vertical)
            .constraints(component_constraints)
            .split(layout[2]);
        for (index, (area, component)) in components.iter().zip(visible_components).enumerate() {
            let mut lines = Vec::new();
            if !component.details.is_empty() {
                lines.push(Line::from(component.details.join("  •  ")));
            }
            let remaining = component
                .expected_remaining
                .map(|duration| format!("  deadline in {}", format_duration(duration)))
                .unwrap_or_default();
            lines.push(Line::from(vec![
                Span::styled("now   ", Style::default().fg(Color::Yellow)),
                Span::raw(&component.activity),
                Span::styled(
                    format!(
                        "  for {}{}",
                        format_duration(component.activity_age),
                        remaining
                    ),
                    theme::base().fg(theme::MUTED),
                ),
            ]));
            if !component.gauges.is_empty() {
                lines.push(Line::from(format_metrics("live", &component.gauges)));
            }
            if !component.counters.is_empty() {
                lines.push(Line::from(format_metrics("total", &component.counters)));
            }
            frame.render_widget(
                Paragraph::new(lines).wrap(Wrap { trim: true }).block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(theme::border(false))
                        .title_style(theme::heading())
                        .title(format!(
                            " {} · {} of {} · page {}/{} ",
                            component.name,
                            first_component + index + 1,
                            snapshot.components.len(),
                            component_page + 1,
                            page_count,
                        )),
                ),
                *area,
            );
        }
    }

    let log_lines = snapshot
        .logs
        .iter()
        .rev()
        .take(OVERVIEW_LOG_LINES)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(StyledLine::to_ratatui_line)
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(log_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border(false))
                .title_style(theme::heading())
                .title("Recent logs"),
        ),
        layout[3],
    );
}

fn render_component_detail(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    snapshot: &DashboardSnapshot,
    selected: usize,
    detail_scroll: u16,
) {
    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(area);
    let visible = usize::from(list_area.height.saturating_sub(2)).max(1);
    let start = selected.saturating_sub(visible.saturating_sub(1));
    let names = snapshot
        .components
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(index, component)| {
            let style = if index == selected {
                theme::selected()
            } else {
                Style::default()
            };
            Line::styled(format!(" {}", component.name), style)
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(names).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border(false))
                .title_style(theme::heading())
                .title(" Components "),
        ),
        list_area,
    );
    let Some(component) = snapshot.components.get(selected) else {
        frame.render_widget(
            Paragraph::new("Waiting for components to register.").block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme::border(false))
                    .title_style(theme::heading())
                    .title(" Details "),
            ),
            detail_area,
        );
        return;
    };
    let mut lines = component
        .details
        .iter()
        .cloned()
        .map(Line::raw)
        .collect::<Vec<_>>();
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        format!("Current: {}", component.activity),
        Style::default().fg(Color::Yellow),
    ));
    lines.push(Line::raw(format!(
        "Activity age: {}",
        format_duration(component.activity_age)
    )));
    if let Some(remaining) = component.expected_remaining {
        lines.push(Line::raw(format!(
            "Deadline in: {}",
            format_duration(remaining)
        )));
    }
    if !component.gauges.is_empty() {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            "Live metrics",
            Style::default().fg(theme::AMBER),
        ));
        lines.extend(
            component
                .gauges
                .iter()
                .map(|(name, value)| Line::raw(format!("{name}: {value}"))),
        );
    }
    if !component.counters.is_empty() {
        lines.push(Line::raw(""));
        lines.push(Line::styled("Totals", Style::default().fg(theme::AMBER)));
        lines.extend(
            component
                .counters
                .iter()
                .map(|(name, value)| Line::raw(format!("{name}: {value}"))),
        );
    }
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((detail_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme::border(false))
                    .title_style(theme::heading())
                    .title(format!(
                        " {} · {} of {} ",
                        component.name,
                        selected + 1,
                        snapshot.components.len()
                    )),
            ),
        detail_area,
    );
}

fn render_resource_detail(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    resources: &ResourceHistory,
) {
    let [sample, graphs_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(area);
    let age = resources.sampled_at.map_or_else(
        || "waiting for first sample".to_string(),
        |at| format!("last sampled {}s ago", at.elapsed().as_secs()),
    );
    frame.render_widget(
        Paragraph::new(format!(" Host and process telemetry · {age}")),
        sample,
    );
    let graphs = Layout::vertical([Constraint::Ratio(1, 3); 3]).split(graphs_area);
    let top = Layout::horizontal([Constraint::Ratio(1, 2); 2]).split(graphs[0]);
    let middle = Layout::horizontal([Constraint::Ratio(1, 2); 2]).split(graphs[1]);
    let bottom = Layout::horizontal([Constraint::Ratio(1, 2); 2]).split(graphs[2]);
    render_sparkline(
        frame,
        top[0],
        percent_graph_title("Host CPU", &resources.host_cpu),
        &resources.host_cpu,
        Some(100),
        theme::AMBER,
    );
    render_sparkline(
        frame,
        top[1],
        memory_graph_title(resources),
        &resources.host_memory,
        Some(100),
        Color::Magenta,
    );
    render_sparkline(
        frame,
        middle[0],
        percent_graph_title("Process CPU", &resources.process_cpu),
        &resources.process_cpu,
        None,
        Color::Yellow,
    );
    render_sparkline(
        frame,
        middle[1],
        rate_graph_title("Network in", &resources.network_rx),
        &resources.network_rx,
        None,
        Color::Green,
    );
    render_sparkline(
        frame,
        bottom[0],
        rate_graph_title("Network out", &resources.network_tx),
        &resources.network_tx,
        None,
        Color::Red,
    );
    render_sparkline(
        frame,
        bottom[1],
        rate_graph_title("Disk I/O", &resources.disk_io),
        &resources.disk_io,
        None,
        Color::LightBlue,
    );
}

fn render_log_detail(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    snapshot: &DashboardSnapshot,
    scroll: usize,
) {
    let visible = usize::from(area.height.saturating_sub(2)).max(1);
    let start = snapshot
        .logs
        .len()
        .saturating_sub(visible.saturating_add(scroll));
    let lines = snapshot
        .logs
        .iter()
        .skip(start)
        .take(visible)
        .map(StyledLine::to_ratatui_line)
        .collect::<Vec<_>>();
    let position = if scroll == 0 { "following" } else { "scrolled" };
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border(false))
                .title_style(theme::heading())
                .title(format!(
                    " Logs · {} retained · {position} ",
                    snapshot.logs.len()
                )),
        ),
        area,
    );
}

fn render_profile_detail(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    snapshot: &DashboardSnapshot,
    detail_scroll: u16,
) {
    let Some(component) = snapshot
        .components
        .iter()
        .find(|component| component.name == "execution profiles")
    else {
        return;
    };
    let mut lines = component
        .details
        .iter()
        .cloned()
        .map(Line::raw)
        .collect::<Vec<_>>();
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        &component.activity,
        Style::default().fg(Color::Yellow),
    ));
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((detail_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Execution profiles "),
            ),
        area,
    );
}

fn render_sparkline(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    title: String,
    values: &[u64],
    max: Option<u64>,
    color: Color,
) {
    let sparkline = Sparkline::default()
        .data(values)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border(false))
                .title_style(theme::heading())
                .title(title),
        )
        .style(Style::default().fg(color));
    let sparkline = match max {
        Some(max) => sparkline.max(max),
        None => sparkline,
    };
    frame.render_widget(sparkline, area);
}

fn component_page_capacity(available_height: u16) -> usize {
    usize::from(available_height.max(COMPONENT_MIN_HEIGHT) / COMPONENT_MIN_HEIGHT)
}

fn dashboard_component_page_capacity(terminal_height: u16) -> usize {
    component_page_capacity(terminal_height.saturating_sub(DASHBOARD_FIXED_HEIGHT))
}

fn component_page_count(component_count: usize, components_per_page: usize) -> usize {
    let components_per_page = components_per_page.max(1);
    (component_count / components_per_page
        + usize::from(!component_count.is_multiple_of(components_per_page)))
    .max(1)
}

fn latest(values: &[u64]) -> u64 {
    values.last().copied().unwrap_or_default()
}

fn percent_graph_title(name: &str, values: &[u64]) -> String {
    format!("{name} · {}% · 60 sec", latest(values))
}

fn memory_graph_title(resources: &ResourceHistory) -> String {
    format!(
        "Host RAM · {}/{} · {}% · 60 sec",
        format_bytes(resources.host_memory_used),
        format_bytes(resources.host_memory_total),
        latest(&resources.host_memory),
    )
}

fn rate_graph_title(name: &str, values: &[u64]) -> String {
    format!("{name} · {}/s · 60 sec", format_bytes(latest(values)))
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn format_metrics<T: std::fmt::Display>(
    prefix: &str,
    metrics: &BTreeMap<&'static str, T>,
) -> String {
    let entries = metrics
        .iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect::<Vec<_>>()
        .join("   ");
    format!("{prefix:<5} {entries}")
}

#[cfg(test)]
mod tests {
    use super::{
        ComponentSnapshot, Dashboard, DashboardSnapshot, RESOURCE_HISTORY_CAPACITY,
        ResourceHistory, RuntimePage, RuntimeView, component_page_capacity, component_page_count,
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
}

mod terminal_claim;
use terminal_claim::TerminalClaim;

mod log_make_writer;
pub use log_make_writer::LogMakeWriter;

mod log_writer;
pub use log_writer::LogWriter;

mod dashboard;
pub use dashboard::Dashboard;

mod component;
use component::Component;

mod dashboard_snapshot;
use dashboard_snapshot::DashboardSnapshot;

mod component_snapshot;
use component_snapshot::ComponentSnapshot;

mod resource_history;
use resource_history::ResourceHistory;

#[cfg(test)]
mod theme_tests;
