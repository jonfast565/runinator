#[allow(unused_imports)]
use super::*;

pub struct SupervisorTui {
    pub(super) page: usize,
    pub(super) nav_focus: bool,
    pub(super) terminal: Terminal<CrosstermBackend<io::Stdout>>,
    pub(super) mode: DashboardMode,
    pub(super) selected: usize,
    pub(super) process_count: usize,
    pub(super) process_names: Vec<String>,
    /// Number of data rows visible in the process table on the last draw. Keeping this alongside
    /// the selection lets left/right move through a whole visible page even after a resize.
    pub(super) process_page_rows: usize,
    pub(super) history: MetricHistory,
    pub(super) active: bool,
    pub(super) _claim: crate::TerminalClaim,
}

impl SupervisorTui {
    /// Enter the dashboard only when both streams point at a real terminal. A pipe continues to
    /// use the script-friendly table renderer instead of emitting control sequences into output.
    pub fn open(mode: DashboardMode) -> Result<Option<Self>, DynError> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Ok(None);
        }

        let claim = crate::claim_terminal()?;
        enable_raw_mode()?;
        let mut terminal = match Terminal::new(CrosstermBackend::new(io::stdout())) {
            Ok(terminal) => terminal,
            Err(error) => {
                let _ = disable_raw_mode();
                return Err(error.into());
            }
        };

        if let Err(error) = execute!(terminal.backend_mut(), EnterAlternateScreen) {
            let _ = disable_raw_mode();
            let _ = terminal.show_cursor();
            return Err(error.into());
        }

        if let Err(error) = crate::splash::show(&mut terminal) {
            let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
            let _ = disable_raw_mode();
            return Err(error.into());
        }

        let mut screen = Self {
            page: 0,
            nav_focus: false,
            terminal,
            mode,
            selected: 0,
            process_count: 0,
            process_names: Vec::new(),
            process_page_rows: 1,
            history: MetricHistory::default(),
            active: true,
            _claim: claim,
        };
        execute!(screen.terminal.backend_mut(), event::EnableMouseCapture)?;
        Ok(Some(screen))
    }

    /// Run a read-only dashboard for a daemon that is already running.
    pub fn watch(mut self, state_file: &Path) -> Result<(), DynError> {
        let mut snapshot = None;
        let mut warning = None;
        let mut next_refresh = Instant::now();

        loop {
            if Instant::now() >= next_refresh {
                match read_snapshot(state_file) {
                    Ok(next) => {
                        warning = crate::snapshot_freshness::warning(
                            next.supervisor_pid,
                            &next.updated_at,
                        );
                        if warning.is_none() {
                            self.observe(&next);
                        } else {
                            self.observe_processes(&next);
                        }
                        snapshot = Some(next);
                    }
                    Err(error) => {
                        warning = Some(format!("Waiting for supervisor state: {error}"));
                    }
                }
                next_refresh = Instant::now() + REFRESH_INTERVAL;
            }

            self.draw(snapshot.as_ref(), warning.as_deref())?;
            match self.poll_input(Duration::from_millis(100))? {
                DashboardAction::Continue => {}
                DashboardAction::CloseMonitor => return Ok(()),
                DashboardAction::StopSupervisor => unreachable!("monitor cannot stop a supervisor"),
            }
        }
    }

    /// Record one fresh state snapshot before it is drawn. The history is intentionally local to
    /// the UI session: snapshots are the durable contract, while rolling chart data has no reason
    /// to outlive an attached monitor.
    pub fn observe(&mut self, snapshot: &StateSnapshot) {
        self.history.observe(snapshot);
        self.observe_processes(snapshot);
    }

    fn observe_processes(&mut self, snapshot: &StateSnapshot) {
        self.selected = retained_process_selection(&self.process_names, self.selected, snapshot);
        self.process_names = snapshot
            .processes
            .iter()
            .map(|item| item.name.clone())
            .collect();
        self.process_count = snapshot.processes.len();
        if snapshot.processes.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(snapshot.processes.len() - 1);
        }
    }

    pub fn draw(
        &mut self,
        snapshot: Option<&StateSnapshot>,
        warning: Option<&str>,
    ) -> Result<(), DynError> {
        let selected = self.selected;
        let page = self.page;
        let nav_focus = self.nav_focus;
        let mode = self.mode;
        let history = &self.history;
        let mut process_page_rows = self.process_page_rows;
        self.terminal.draw(|frame| {
            process_page_rows = if page == 0 {
                visible_process_rows(frame.area().height)
            } else {
                usize::from(
                    frame
                        .area()
                        .height
                        .saturating_sub(4 + PROCESS_TABLE_CHROME_ROWS),
                )
                .max(1)
            };
            render(
                frame,
                snapshot,
                warning,
                history,
                SupervisorView {
                    selected,
                    mode,
                    process_page_rows,
                    page,
                    nav_focus,
                },
            )
        })?;
        self.process_page_rows = process_page_rows;
        Ok(())
    }

    pub fn poll_input(&mut self, timeout: Duration) -> Result<DashboardAction, DynError> {
        if !event::poll(timeout)? {
            return Ok(DashboardAction::Continue);
        }

        let key = match event::read()? {
            Event::Key(key) => key,
            Event::Mouse(mouse) => {
                use event::{KeyEvent, MouseButton, MouseEventKind};
                let size = self.terminal.size()?;
                let area = Rect::new(0, 0, size.width, size.height);
                let layout = shell::layout(area, self.page != 2);
                let point = ratatui::layout::Position::new(mouse.column, mouse.row);
                let navigation = if self.nav_focus && layout.sidebar.width == 0 {
                    layout.content
                } else {
                    layout.sidebar
                };
                if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && navigation.contains(point)
                {
                    if let Some(index) = mouse.row.checked_sub(navigation.y + 2)
                        && (index as usize) < PAGES.len()
                    {
                        self.page = index as usize;
                        self.nav_focus = true;
                    }
                    return Ok(DashboardAction::Continue);
                }
                if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    match shell::command_at(
                        layout.footer,
                        &crate::command::monitor_commands(
                            self.mode == DashboardMode::ForegroundSupervisor,
                        ),
                        point,
                    ) {
                        Some(key) => key,
                        _ => {
                            self.nav_focus = false;
                            if layout.content.contains(point) && self.page <= 1 {
                                let top = layout.content.y + if self.page == 0 { 8 } else { 0 };
                                if let Some(row) = mouse.row.checked_sub(top + 3) {
                                    let start = self
                                        .selected
                                        .saturating_sub(self.process_page_rows.saturating_sub(1));
                                    self.selected = (start + row as usize)
                                        .min(self.process_count.saturating_sub(1));
                                }
                            }
                            return Ok(DashboardAction::Continue);
                        }
                    }
                } else if matches!(
                    mouse.kind,
                    MouseEventKind::ScrollDown | MouseEventKind::ScrollUp
                ) {
                    self.nav_focus = navigation.contains(point);
                    KeyEvent::new(
                        if mouse.kind == MouseEventKind::ScrollDown {
                            KeyCode::Down
                        } else {
                            KeyCode::Up
                        },
                        KeyModifiers::NONE,
                    )
                } else {
                    return Ok(DashboardAction::Continue);
                }
            }
            _ => return Ok(DashboardAction::Continue),
        };
        if key.kind == KeyEventKind::Release {
            return Ok(DashboardAction::Continue);
        }

        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab | KeyCode::F(4)) {
            self.nav_focus = !self.nav_focus;
            return Ok(DashboardAction::Continue);
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Left | KeyCode::Right)
        {
            self.page = if key.code == KeyCode::Right {
                (self.page + 1) % PAGES.len()
            } else {
                (self.page + PAGES.len() - 1) % PAGES.len()
            };
            return Ok(DashboardAction::Continue);
        }
        if self.nav_focus {
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => self.page = (self.page + 1) % PAGES.len(),
                KeyCode::Up | KeyCode::Char('k') => {
                    self.page = (self.page + PAGES.len() - 1) % PAGES.len()
                }
                KeyCode::Enter | KeyCode::Esc => self.nav_focus = false,
                _ => return self.handle_content_key(key),
            }
            return Ok(DashboardAction::Continue);
        }
        self.handle_content_key(key)
    }

    fn handle_content_key(&mut self, key: event::KeyEvent) -> Result<DashboardAction, DynError> {
        match key.code {
            KeyCode::Enter => self.page = 2,
            KeyCode::Esc if self.page == 2 => self.page = 0,
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected = self.selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.process_count > 0 {
                    self.selected = (self.selected + 1).min(self.process_count - 1);
                }
            }
            KeyCode::Left | KeyCode::PageUp | KeyCode::Char('h') => {
                self.selected = previous_process_page(self.selected, self.process_page_rows);
            }
            KeyCode::Right | KeyCode::PageDown | KeyCode::Char('l') => {
                self.selected =
                    next_process_page(self.selected, self.process_count, self.process_page_rows);
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                return Ok(match self.mode {
                    DashboardMode::Monitor => DashboardAction::CloseMonitor,
                    DashboardMode::ForegroundSupervisor => DashboardAction::StopSupervisor,
                });
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return Ok(match self.mode {
                    DashboardMode::Monitor => DashboardAction::CloseMonitor,
                    DashboardMode::ForegroundSupervisor => DashboardAction::StopSupervisor,
                });
            }
            _ => {}
        }
        Ok(DashboardAction::Continue)
    }

    pub(super) fn restore(&mut self) -> io::Result<()> {
        if !self.active {
            return Ok(());
        }
        self.active = false;

        let mut result = execute!(
            self.terminal.backend_mut(),
            event::DisableMouseCapture,
            LeaveAlternateScreen
        );
        if let Err(error) = disable_raw_mode()
            && result.is_ok()
        {
            result = Err(error);
        }
        if let Err(error) = self.terminal.show_cursor()
            && result.is_ok()
        {
            result = Err(error);
        }
        result
    }
}

impl Drop for SupervisorTui {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
