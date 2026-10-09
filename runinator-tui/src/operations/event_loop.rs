use super::*;
use super::{operation_job::OperationJob, refresh_result};
use futures_util::{FutureExt, future::LocalBoxFuture};
use ratatui::layout::Rect;

impl State {
    pub(super) async fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<(), Error> {
        self.run_loop(terminal, || {
            if event::poll(Duration::ZERO)? {
                event::read().map(Some)
            } else {
                Ok(None)
            }
        })
        .await
    }

    pub(super) async fn run_loop<B: ratatui::backend::Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        mut read_event: impl FnMut() -> io::Result<Option<Event>>,
    ) -> Result<(), Error>
    where
        B::Error: std::error::Error + Send + Sync + 'static,
    {
        let started = tokio::time::Instant::now();
        let mut initial = true;
        let mut requests = refresh_result::requests(self);
        let mut next_refresh = Instant::now() + REFRESH;
        let mut next_local_refresh = Instant::now();
        let mut generation = 0_u64;
        let mut command: Option<OperationJob> = None;
        let mut auxiliary: Option<LocalBoxFuture<'static, (Tab, State)>> = None;
        let mut progress_request: Option<LocalBoxFuture<'static, RunProgress>> = None;
        let mut next_progress = Instant::now();
        let mut last_view = (self.tab, self.query.clone(), self.log_level_filter.clone());
        loop {
            while let Some(Some(result)) = requests.next().now_or_never() {
                result.apply(self);
            }
            if initial && requests.is_empty() && started.elapsed() >= Duration::from_secs(2) {
                initial = false;
                self.status = "Ready · F4 commands · Tab focus · / search".into();
            }
            if let Some(job) = &mut command
                && let Some((mut result, outcome)) = job.future.as_mut().now_or_never()
            {
                let same_context = job.generation == generation;
                let quit = outcome?;
                if quit {
                    return Ok(());
                }
                result.busy = false;
                if same_context {
                    *self = result;
                } else {
                    self.status = result.status;
                }
                self.busy = false;
                command = None;
                auxiliary = None;
                progress_request = None;
                requests = refresh_result::requests(self);
                next_refresh = Instant::now() + REFRESH;
                next_progress = Instant::now();
            }
            if let Some(job) = &mut auxiliary
                && let Some((tab, result)) = job.as_mut().now_or_never()
            {
                if tab == self.tab {
                    let selected = self.selected_id();
                    self.workflow_triggers = result.workflow_triggers;
                    self.pipeline_triggers = result.pipeline_triggers;
                    self.adapters = result.adapters;
                    self.adapter_health = result.adapter_health;
                    self.skipped_schedules = result.skipped_schedules;
                    self.auxiliary_refreshed_at = result.auxiliary_refreshed_at;
                    if let Some(error) = result.source_errors.get(tab.name()) {
                        self.source_errors.insert(tab.name().into(), error.clone());
                    } else {
                        self.source_errors.remove(tab.name());
                        self.source_updated
                            .insert(tab.name().into(), Instant::now());
                    }
                    self.restore_selection(selected);
                }
                auxiliary = None;
            }
            if let Some(job) = &mut progress_request
                && let Some(result) = job.as_mut().now_or_never()
            {
                if let Some(current) = &mut self.progress
                    && current.id == result.id
                    && current.kind == result.kind
                {
                    let selected = current
                        .rows
                        .get(current.selected)
                        .map(|row| (row.effect_id, row.member_run_id, row.name.clone()));
                    current.rows = result.rows;
                    if let Some(index) = selected.and_then(|key| {
                        current.rows.iter().position(|row| {
                            (row.effect_id, row.member_run_id, row.name.clone()) == key
                        })
                    }) {
                        current.selected = index;
                    }
                    current.summary = result.summary;
                    current.json = result.json;
                    current.effects = result.effects;
                    current.journal = result.journal;
                    current.stale = result.stale;
                    current.updated_at = result.updated_at;
                    current.updated_ms = result.updated_ms;
                }
                progress_request = None;
            }
            let view = (self.tab, self.query.clone(), self.log_level_filter.clone());
            if command.is_none() && view != last_view {
                requests = refresh_result::requests(self);
                auxiliary = None;
                self.auxiliary_refreshed_at = None;
                last_view = view;
                next_refresh = Instant::now() + REFRESH;
            }
            if command.is_none() && !initial {
                if requests.is_empty() && Instant::now() >= next_refresh {
                    requests = refresh_result::requests(self);
                    next_refresh = Instant::now() + REFRESH;
                }
                if auxiliary.is_none()
                    && matches!(self.tab, Tab::Schedules | Tab::Ingress | Tab::Diagnostics)
                    && self
                        .auxiliary_refreshed_at
                        .is_none_or(|at| at.elapsed() > Duration::from_secs(15))
                {
                    let mut snapshot = self.clone();
                    self.auxiliary_refreshed_at = Some(Instant::now());
                    auxiliary = Some(
                        async move {
                            if tokio::time::timeout(
                                Duration::from_secs(4),
                                snapshot.refresh_auxiliary(),
                            )
                            .await
                            .is_err()
                            {
                                snapshot.status =
                                    "request timed out; showing last successful data".into();
                                snapshot
                                    .source_errors
                                    .insert(snapshot.tab.name().into(), snapshot.status.clone());
                                snapshot.auxiliary_refreshed_at = Some(Instant::now());
                            }
                            (snapshot.tab, snapshot)
                        }
                        .boxed_local(),
                    );
                }
                if progress_request.is_none()
                    && Instant::now() >= next_progress
                    && let Some(mut progress) = self.progress.clone()
                {
                    let client = self.client.clone();
                    progress_request = Some(
                        async move {
                            progress.refresh(&client).await;
                            progress
                        }
                        .boxed_local(),
                    );
                    next_progress = Instant::now() + REFRESH;
                }
            }
            if Instant::now() >= next_local_refresh {
                self.refresh_local();
                next_local_refresh = Instant::now() + LOCAL_REFRESH;
            }
            terminal.draw(|frame| {
                if initial {
                    crate::splash::draw_styled(frame, started.elapsed(), super::theme::heading());
                } else {
                    self.draw(frame);
                }
            })?;
            let Some(input_event) = read_event()? else {
                tokio::time::sleep(Duration::from_millis(30)).await;
                continue;
            };
            let size = terminal.size()?;
            let area = Rect::new(0, 0, size.width, size.height);
            let key = match input_event {
                Event::Key(key) if key.kind == KeyEventKind::Press => Some(key),
                Event::Mouse(mouse) if !initial => {
                    if command.is_some() && self.input.is_some() {
                        None
                    } else {
                        if matches!(
                            mouse.kind,
                            event::MouseEventKind::Down(_)
                                | event::MouseEventKind::ScrollDown
                                | event::MouseEventKind::ScrollUp
                        ) {
                            generation = generation.wrapping_add(1);
                        }
                        self.mouse_key(mouse, area)
                    }
                }
                _ => None,
            };
            let Some(key) = key else { continue };
            if initial {
                if matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))
                    || key.code == KeyCode::Char('c')
                        && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    return Ok(());
                }
                continue;
            }
            if command.is_some() && !self.safe_while_busy(key) {
                self.status =
                    "Request pending · navigation remains available · wait before another action"
                        .into();
                continue;
            }
            generation = generation.wrapping_add(1);
            let Some(key) = self.ui_key(key, area) else {
                continue;
            };
            if key.code == KeyCode::Char('r')
                && key.modifiers.contains(KeyModifiers::CONTROL)
                && self.input.is_none()
            {
                if requests.is_empty() {
                    requests = refresh_result::requests(self);
                }
                self.auxiliary_refreshed_at = None;
                continue;
            }
            if command.is_some() {
                // only local navigation reaches this branch; it never starts another request.
                if self.handle_input(key).await? {
                    return Ok(());
                }
                continue;
            }
            let mut job = OperationJob::new(self.clone(), key, generation);
            if let Some((result, outcome)) = job.future.as_mut().now_or_never() {
                if outcome? {
                    return Ok(());
                }
                *self = result;
            } else {
                self.busy = true;
                self.status = "Request pending… · duplicate actions are disabled".into();
                requests.clear();
                auxiliary = None;
                progress_request = None;
                command = Some(job);
            }
        }
    }

    pub(super) fn safe_while_busy(&self, key: KeyEvent) -> bool {
        if matches!(self.input, Some(InputMode::Search(_))) {
            return true;
        }
        if self.input.is_some() {
            return key.code == KeyCode::Esc;
        }
        matches!(
            key.code,
            KeyCode::Up
                | KeyCode::Down
                | KeyCode::Tab
                | KeyCode::BackTab
                | KeyCode::Left
                | KeyCode::Right
                | KeyCode::Esc
                | KeyCode::Char('q')
                | KeyCode::Char('j')
                | KeyCode::Char('k')
                | KeyCode::Char('/')
        ) || key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
    }
}
