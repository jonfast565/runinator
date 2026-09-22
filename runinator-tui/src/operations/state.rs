#[allow(unused_imports)]
use super::*;

pub(super) struct State {
    pub(super) client: Client,
    pub(super) server: String,
    pub(super) tab: Tab,
    pub(super) selected: usize,
    pub(super) query: String,
    pub(super) input: Option<InputMode>,
    pub(super) workflows: Vec<WorkflowDefinition>,
    pub(super) pipelines: Vec<Pipeline>,
    pub(super) runs: Vec<WorkflowRun>,
    pub(super) pipeline_runs: Vec<PipelineRun>,
    pub(super) workflow_history: bool,
    pub(super) pipeline_history: bool,
    pub(super) workflow_page: Option<RunPage<WorkflowRun>>,
    pub(super) pipeline_page: Option<RunPage<PipelineRun>>,
    pub(super) workflow_page_request: RunPageRequest,
    pub(super) pipeline_page_request: RunPageRequest,
    pub(super) workflow_previous: Vec<Option<String>>,
    pub(super) pipeline_previous: Vec<Option<String>>,
    pub(super) missions: Vec<OrchestrationBinding>,
    pub(super) mission_recipes: Vec<Pipeline>,
    pub(super) approvals: Vec<Value>,
    pub(super) workflow_triggers: Vec<WorkflowTrigger>,
    pub(super) pipeline_triggers: Vec<PipelineTrigger>,
    pub(super) adapters: Vec<AdapterDefinition>,
    pub(super) adapter_health: Value,
    pub(super) active_adapter: Option<uuid::Uuid>,
    pub(super) adapter_deliveries: Vec<AdapterDeliveryRecord>,
    pub(super) adapter_attempts: Vec<AdapterPollAttempt>,
    pub(super) schedule_detail: Option<ScheduleEntry>,
    pub(super) schedule_next_cursor: Option<String>,
    pub(super) schedule_firings: Vec<TriggerFiringRecord>,
    pub(super) skipped_schedules: Vec<(uuid::Uuid, i64)>,
    pub(super) auxiliary_refreshed_at: Option<Instant>,
    pub(super) selections: [usize; Tab::ALL.len()],
    pub(super) filters: [String; Tab::ALL.len()],
    pub(super) groups: Vec<ProvisionedGroup>,
    pub(super) replicas: Option<ReplicaListResponse>,
    pub(super) logs: Vec<RuntimeLogRecord>,
    pub(super) logs_paused: bool,
    pub(super) log_level_filter: Option<String>,
    pub(super) status: String,
    pub(super) refreshed_at: Option<Instant>,
    pub(super) local_path: Option<PathBuf>,
    pub(super) local_snapshot: Option<LocalDashboardSnapshot>,
    pub(super) system_profile: Option<SystemProfileResponse>,
    pub(super) detail: Option<(String, Vec<String>)>,
    pub(super) detail_json: Option<Vec<String>>,
    pub(super) detail_raw: bool,
    pub(super) detail_scroll: u16,
    pub(super) progress: Option<RunProgress>,
}

impl State {
    pub(super) fn new(
        client: Client,
        server: String,
        local_path: Option<PathBuf>,
        system_profile: Option<SystemProfileResponse>,
    ) -> Self {
        Self {
            client,
            server,
            tab: Tab::Overview,
            selected: 0,
            query: String::new(),
            input: None,
            workflows: Vec::new(),
            pipelines: Vec::new(),
            runs: Vec::new(),
            pipeline_runs: Vec::new(),
            workflow_history: false,
            pipeline_history: false,
            workflow_page: None,
            pipeline_page: None,
            workflow_page_request: RunPageRequest {
                descending: true,
                limit: 50,
                ..Default::default()
            },
            pipeline_page_request: RunPageRequest {
                descending: true,
                limit: 50,
                ..Default::default()
            },
            workflow_previous: Vec::new(),
            pipeline_previous: Vec::new(),
            missions: Vec::new(),
            mission_recipes: Vec::new(),
            approvals: Vec::new(),
            workflow_triggers: Vec::new(),
            pipeline_triggers: Vec::new(),
            adapters: Vec::new(),
            adapter_health: Value::Null,
            active_adapter: None,
            adapter_deliveries: Vec::new(),
            adapter_attempts: Vec::new(),
            schedule_detail: None,
            schedule_next_cursor: None,
            schedule_firings: Vec::new(),
            skipped_schedules: Vec::new(),
            auxiliary_refreshed_at: None,
            selections: [0; Tab::ALL.len()],
            filters: std::array::from_fn(|_| String::new()),
            groups: Vec::new(),
            replicas: None,
            logs: Vec::new(),
            logs_paused: false,
            log_level_filter: None,
            status: "connecting".into(),
            refreshed_at: None,
            local_path,
            local_snapshot: None,
            system_profile,
            detail: None,
            detail_json: None,
            detail_raw: false,
            detail_scroll: 0,
            progress: None,
        }
    }

    pub(super) async fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<(), Error> {
        let mut next_refresh = Instant::now() + REFRESH;
        let mut next_local_refresh = Instant::now();
        loop {
            if Instant::now() >= next_local_refresh {
                self.refresh_local();
                next_local_refresh = Instant::now() + LOCAL_REFRESH;
            }
            terminal.draw(|frame| self.draw(frame))?;
            if Instant::now() >= next_refresh {
                if let Some(progress) = &mut self.progress {
                    progress.refresh(&self.client).await;
                } else {
                    self.refresh().await;
                }
                next_refresh = Instant::now() + REFRESH;
            }
            if matches!(self.tab, Tab::Schedules | Tab::Ingress | Tab::Diagnostics)
                && self
                    .auxiliary_refreshed_at
                    .is_none_or(|at| at.elapsed() > Duration::from_secs(15))
            {
                self.refresh_auxiliary().await;
            }
            if !event::poll(Duration::from_millis(100))? {
                continue;
            }
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if self.handle_input(key).await? {
                break;
            }
        }
        Ok(())
    }

    pub(super) async fn handle_input(&mut self, key: KeyEvent) -> Result<bool, Error> {
        if key.code == KeyCode::Enter
            && let Some(progress) = &self.progress
            && progress.inspection.is_none()
            && let Some(run_id) = progress
                .rows
                .get(progress.selected)
                .and_then(|row| row.member_run_id)
        {
            match RunProgress::load(&self.client, run_id, ProgressKind::Workflow).await {
                Ok(next) => self.progress = Some(next),
                Err(error) => self.status = format!("member run unavailable: {error}"),
            }
            return Ok(false);
        }
        if let Some(progress) = &mut self.progress {
            if let Some(path) = &mut progress.download_path {
                match key.code {
                    KeyCode::Esc => progress.download_path = None,
                    KeyCode::Backspace => {
                        path.pop();
                    }
                    KeyCode::Enter => {
                        let destination = progress.download_path.take().unwrap_or_default();
                        progress
                            .save_artifact(&self.client, &destination, false)
                            .await;
                    }
                    KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        path.push(character)
                    }
                    _ => {}
                }
                return Ok(false);
            }
            if let Some(path) = progress.pending_overwrite.take() {
                if matches!(key.code, KeyCode::Char('y') | KeyCode::Char('Y')) {
                    progress.save_artifact(&self.client, &path, true).await;
                } else if !matches!(
                    key.code,
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc
                ) {
                    progress.pending_overwrite = Some(path);
                }
                return Ok(false);
            }
            if progress.inspection.is_some() {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => progress.inspection = None,
                    KeyCode::Down | KeyCode::Char('j') => {
                        progress.inspection_scroll = progress.inspection_scroll.saturating_add(1)
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        progress.inspection_scroll = progress.inspection_scroll.saturating_sub(1)
                    }
                    KeyCode::Char(number @ '1'..='9') => {
                        let index = number as usize - '1' as usize;
                        if index < progress.artifacts.len() {
                            progress.artifact_selected = index;
                        }
                    }
                    KeyCode::Char('d') if !progress.artifacts.is_empty() => {
                        progress.download_path = Some(String::new())
                    }
                    _ => {}
                }
                return Ok(false);
            }
            match key.code {
                KeyCode::Esc if progress.mode == ProgressMode::Help => {
                    progress.mode = ProgressMode::Graph
                }
                KeyCode::Esc | KeyCode::Char('q') => self.progress = None,
                KeyCode::Char('?') => {
                    progress.mode = ProgressMode::Help;
                    progress.selected = 0;
                }
                KeyCode::Char('g') => {
                    progress.mode = ProgressMode::Graph;
                    progress.selected = 0;
                }
                KeyCode::Char('t') => {
                    progress.mode = ProgressMode::Gantt;
                    progress.selected = 0;
                }
                KeyCode::Char('s') => {
                    progress.mode = ProgressMode::Summary;
                    progress.selected = 0;
                }
                KeyCode::F(2) => {
                    progress.mode = ProgressMode::Json;
                    progress.selected = 0;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    progress.selected = progress.selected.saturating_add(1).min(
                        match progress.mode {
                            ProgressMode::Graph | ProgressMode::Gantt => progress.rows.len(),
                            ProgressMode::Summary => progress.summary.len(),
                            ProgressMode::Json => progress.json.len(),
                            ProgressMode::Help => 8,
                        }
                        .saturating_sub(1),
                    )
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    progress.selected = progress.selected.saturating_sub(1)
                }
                KeyCode::Char('r') => progress.refresh(&self.client).await,
                KeyCode::Enter
                    if matches!(progress.mode, ProgressMode::Graph | ProgressMode::Gantt) =>
                {
                    progress.inspect_selected(&self.client).await
                }
                _ => {}
            }
            return Ok(false);
        }
        if self.detail.is_some() {
            match key.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                    self.detail = None;
                    self.detail_json = None;
                    self.detail_raw = false;
                    self.schedule_detail = None;
                    self.schedule_next_cursor = None;
                    self.schedule_firings.clear();
                }
                KeyCode::Char('n') if self.schedule_next_cursor.is_some() => {
                    self.load_more_schedule_history().await;
                }
                KeyCode::Char('o') if self.schedule_detail.is_some() => {
                    if let (Some(entry), Some(run_id)) = (
                        self.schedule_detail.as_ref(),
                        self.schedule_firings
                            .get(self.detail_scroll as usize)
                            .and_then(|item| item.run_id),
                    ) {
                        let kind = match entry {
                            ScheduleEntry::Workflow(_) => ProgressKind::Workflow,
                            ScheduleEntry::Pipeline(_) => ProgressKind::Pipeline,
                        };
                        match RunProgress::load(&self.client, run_id, kind).await {
                            Ok(progress) => {
                                self.progress = Some(progress);
                                self.detail = None;
                                self.detail_json = None;
                                self.schedule_detail = None;
                            }
                            Err(error) => self.status = format!("linked run unavailable: {error}"),
                        }
                    } else {
                        self.status = "selected firing has no linked run".into();
                    }
                }
                KeyCode::F(2) if self.detail_json.is_some() => {
                    self.detail_raw = !self.detail_raw;
                    self.detail_scroll = 0;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.detail_scroll = self.detail_scroll.saturating_add(1);
                    if self.schedule_detail.is_some() {
                        self.detail_scroll = self
                            .detail_scroll
                            .min(self.schedule_firings.len().saturating_sub(1) as u16);
                    }
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.detail_scroll = self.detail_scroll.saturating_sub(1)
                }
                _ => {}
            }
            return Ok(false);
        }
        if !matches!(self.input.as_ref(), Some(InputMode::Confirm(_)))
            && let Some(adapter_id) = self.active_adapter
        {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    self.active_adapter = None;
                    self.selected = self.selections[Tab::Ingress.index()];
                }
                KeyCode::Up | KeyCode::Char('k') => self.selected = self.selected.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    self.selected = self
                        .selected
                        .saturating_add(1)
                        .min(self.adapter_deliveries.len().saturating_sub(1))
                }
                KeyCode::Char('r') => self.load_adapter(adapter_id).await,
                KeyCode::Char('p') => {
                    match self
                        .client
                        .fetch_orchestration_adapter_poll_status(adapter_id)
                        .await
                    {
                        Ok(poll) => self.set_inspection(
                            "Adapter poll status".into(),
                            vec![
                                format!("Adapter: {adapter_id}"),
                                serde_json::to_string_pretty(&poll).unwrap_or_default(),
                            ],
                            &poll,
                        ),
                        Err(error) => self.status = format!("poll status unavailable: {error}"),
                    }
                }
                KeyCode::Char('o') => {
                    let attempts = self.adapter_attempts.clone();
                    let lines = attempts
                        .iter()
                        .map(|attempt| {
                            format!(
                                "{} · {} · {} · {}",
                                attempt.created_at,
                                attempt.state,
                                attempt.id,
                                attempt.error.as_deref().unwrap_or("no error"),
                            )
                        })
                        .collect();
                    self.set_inspection("Adapter poll attempts".into(), lines, &attempts);
                }
                KeyCode::Enter => {
                    if let Some(delivery) = self.adapter_deliveries.get(self.selected).cloned() {
                        self.set_inspection(
                            format!("Delivery {}", delivery.id),
                            vec![
                                format!(
                                    "State: {} · approved: {}",
                                    delivery.state, delivery.approved
                                ),
                                format!(
                                    "Received: {} · updated: {}",
                                    delivery.received_at, delivery.updated_at
                                ),
                                format!("Error: {}", delivery.error.as_deref().unwrap_or("none")),
                            ],
                            &delivery,
                        );
                    }
                }
                KeyCode::Char(choice @ ('a' | 't' | 'd')) => {
                    if let Some(delivery) = self.adapter_deliveries.get(self.selected) {
                        let decidable =
                            matches!(delivery.state.as_str(), "held" | "failed" | "rejected")
                                && !(delivery.state == "held"
                                    && delivery.hold_mode == Some(ExternalIngressGateMode::Paused));
                        if decidable && (choice == 'd' || delivery.event.is_some()) {
                            let decision = match choice {
                                'a' => "approve",
                                't' => "retry",
                                _ => "drop",
                            };
                            self.input =
                                Some(InputMode::Confirm(ConfirmAction::DeliveryDecision {
                                    adapter_id,
                                    delivery_id: delivery.id,
                                    decision: decision.into(),
                                }));
                        } else {
                            self.status =
                                "decision unavailable for this delivery state or event".into();
                        }
                    }
                }
                _ => {}
            }
            return Ok(false);
        }
        if let Some(InputMode::Confirm(confirm)) = self.input.take() {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => self.confirm(confirm).await,
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.status = "action cancelled".into();
                }
                _ => self.input = Some(InputMode::Confirm(confirm)),
            }
            return Ok(false);
        }
        if let Some(mut input) = self.input.take() {
            let buffer = match &mut input {
                InputMode::Search(buffer)
                | InputMode::Command(buffer)
                | InputMode::ScheduleTarget(buffer)
                | InputMode::LaunchJson(buffer)
                | InputMode::PipelineLaunchJson(buffer)
                | InputMode::MissionRecipe(buffer) => buffer,
                InputMode::LaunchForm(form) => &mut form.buffer,
                InputMode::PipelineLaunchForm(form) => &mut form.buffer,
                InputMode::MissionLaunchForm(form) => &mut form.buffer,
                InputMode::ReplayStep { buffer, .. } => buffer,
                InputMode::MissionSteer { buffer, .. } => buffer,
                InputMode::ScheduleCron { buffer, .. } => buffer,
                InputMode::RunFilter { buffer, .. } => buffer,
                InputMode::Confirm(_) => unreachable!("confirmations are handled above"),
            };
            match key.code {
                KeyCode::Esc => return Ok(false),
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Enter => {
                    match input {
                        InputMode::Search(value) => {
                            self.query = value;
                            self.filters[self.tab.index()] = self.query.clone();
                            self.selected = 0;
                        }
                        InputMode::Command(value) => self.run_palette_command(&value).await,
                        InputMode::ScheduleTarget(value) => self.choose_schedule_target(&value),
                        InputMode::ScheduleCron {
                            pipeline,
                            owner_id,
                            original,
                            buffer,
                        } => {
                            self.save_schedule(pipeline, owner_id, original, &buffer)
                                .await;
                        }
                        InputMode::RunFilter { pipeline, buffer } => {
                            self.apply_run_filter(pipeline, &buffer).await
                        }
                        InputMode::LaunchJson(value) => self.launch_json(&value).await,
                        InputMode::PipelineLaunchJson(value) => {
                            self.launch_pipeline_json(&value).await
                        }
                        InputMode::LaunchForm(mut form) => match form.advance() {
                            Ok(true) => self.launch_form(form).await,
                            Ok(false) => self.input = Some(InputMode::LaunchForm(form)),
                            Err(error) => {
                                self.status = error;
                                self.input = Some(InputMode::LaunchForm(form));
                            }
                        },
                        InputMode::PipelineLaunchForm(mut form) => match form.advance() {
                            Ok(true) => self.launch_pipeline_form(form).await,
                            Ok(false) => self.input = Some(InputMode::PipelineLaunchForm(form)),
                            Err(error) => {
                                self.status = error;
                                self.input = Some(InputMode::PipelineLaunchForm(form));
                            }
                        },
                        InputMode::MissionRecipe(value) => self.select_mission_recipe(&value),
                        InputMode::MissionLaunchForm(mut form) => match form.advance() {
                            Ok(true) => self.launch_mission(form).await,
                            Ok(false) => self.input = Some(InputMode::MissionLaunchForm(form)),
                            Err(error) => {
                                self.status = error;
                                self.input = Some(InputMode::MissionLaunchForm(form));
                            }
                        },
                        InputMode::ReplayStep { run_id, buffer } => {
                            let step = buffer.trim();
                            if step.is_empty() {
                                self.status = "a replay step id is required".into();
                            } else {
                                self.replay_from(run_id, Some(step.to_string())).await;
                            }
                        }
                        InputMode::MissionSteer { mission_id, buffer } => {
                            let message = buffer.trim();
                            if message.is_empty() {
                                self.status = "a steering message is required".into();
                            } else {
                                self.status =
                                    match self.client.steer_mission(mission_id, message).await {
                                        Ok(response) => response.message,
                                        Err(error) => format!("steering failed: {error}"),
                                    };
                            }
                        }
                        InputMode::Confirm(_) => unreachable!("confirmations are handled above"),
                    }
                    return Ok(false);
                }
                KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    buffer.push(character);
                }
                _ => {}
            }
            self.input = Some(input);
            return Ok(false);
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(true),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(true),
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => {
                self.switch_tab(self.tab.next());
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.switch_tab(self.tab.previous());
            }
            KeyCode::Char('h') if self.tab == Tab::WorkflowRuns => {
                self.workflow_history = !self.workflow_history;
                self.selected = 0;
                if self.workflow_history {
                    self.workflow_page_request.cursor = None;
                    self.workflow_previous.clear();
                    self.load_run_page(false).await;
                } else {
                    self.status = "showing non-terminal workflow runs".into();
                }
            }
            KeyCode::Char('h') if self.tab == Tab::PipelineRuns => {
                self.pipeline_history = !self.pipeline_history;
                self.selected = 0;
                if self.pipeline_history {
                    self.pipeline_page_request.cursor = None;
                    self.pipeline_previous.clear();
                    self.load_run_page(true).await;
                } else {
                    self.status = "showing non-terminal pipeline runs".into();
                }
            }
            KeyCode::Down | KeyCode::Char('j') => self.selected = self.selected.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => self.selected = self.selected.saturating_sub(1),
            KeyCode::Char('/') => self.input = Some(InputMode::Search(self.query.clone())),
            KeyCode::Char('f' | 'F')
                if matches!(self.tab, Tab::WorkflowRuns | Tab::PipelineRuns) =>
            {
                self.input = Some(InputMode::RunFilter {
                    pipeline: self.tab == Tab::PipelineRuns,
                    buffer: String::new(),
                });
            }
            KeyCode::Char('o') if matches!(self.tab, Tab::WorkflowRuns | Tab::PipelineRuns) => {
                let pipeline = self.tab == Tab::PipelineRuns;
                let request = if pipeline {
                    &mut self.pipeline_page_request
                } else {
                    &mut self.workflow_page_request
                };
                request.descending = !request.descending;
                request.cursor = None;
                if pipeline {
                    self.pipeline_previous.clear();
                    self.pipeline_history = true;
                } else {
                    self.workflow_previous.clear();
                    self.workflow_history = true;
                }
                self.load_run_page(pipeline).await;
            }
            KeyCode::Char('n') if matches!(self.tab, Tab::WorkflowRuns | Tab::PipelineRuns) => {
                self.next_run_page(self.tab == Tab::PipelineRuns).await;
            }
            KeyCode::Char('b') if matches!(self.tab, Tab::WorkflowRuns | Tab::PipelineRuns) => {
                self.previous_run_page(self.tab == Tab::PipelineRuns).await;
            }
            KeyCode::Char(':') => self.input = Some(InputMode::Command(String::new())),
            KeyCode::Char('?') => self.show_help(),
            KeyCode::Char(choice @ ('a' | 'r')) if self.tab == Tab::Attention => {
                self.resolve_approval(choice == 'a').await;
            }
            KeyCode::Char('r') => self.refresh().await,
            KeyCode::Char('n') if self.tab == Tab::Workflows => {
                let Some(workflow) = self.filtered_workflows().get(self.selected).copied() else {
                    return Ok(false);
                };
                match LaunchForm::new(workflow) {
                    Ok(form) => self.input = Some(InputMode::LaunchForm(form)),
                    Err(error) => self.status = error,
                }
            }
            KeyCode::Char('n') if self.tab == Tab::Pipelines => {
                let Some(pipeline) = self.filtered_pipelines().get(self.selected).copied() else {
                    return Ok(false);
                };
                let input = if Self::is_mission_recipe(pipeline) {
                    MissionLaunchForm::new(pipeline).map(InputMode::MissionLaunchForm)
                } else {
                    PipelineLaunchForm::new(pipeline).map(InputMode::PipelineLaunchForm)
                };
                match input {
                    Ok(input) => self.input = Some(input),
                    Err(error) => self.status = error,
                }
            }
            KeyCode::F(2) if self.tab == Tab::Workflows => {
                self.input = Some(InputMode::LaunchJson("{}".into()))
            }
            KeyCode::F(2) if self.tab == Tab::Pipelines => {
                if self
                    .filtered_pipelines()
                    .get(self.selected)
                    .is_some_and(|pipeline| Self::is_mission_recipe(pipeline))
                {
                    self.status = "mission recipes use the guided ingress form (n)".into();
                } else {
                    self.input = Some(InputMode::PipelineLaunchJson("{}".into()));
                }
            }
            KeyCode::Char('e') if self.tab == Tab::Workflows => self.toggle_workflow().await,
            KeyCode::Char('e') if self.tab == Tab::Pipelines => self.toggle_pipeline().await,
            KeyCode::Char('+') if self.tab == Tab::Components => self.scale(1).await,
            KeyCode::Char('-') if self.tab == Tab::Components => self.scale(-1).await,
            KeyCode::Char('p') if self.tab == Tab::WorkflowRuns => self.run_action("pause").await,
            KeyCode::Char('u') if self.tab == Tab::WorkflowRuns => self.run_action("resume").await,
            KeyCode::Char('x') if self.tab == Tab::WorkflowRuns => {
                if let Some(run) = self.filtered_runs().get(self.selected) {
                    let id = run.id;
                    let reason = Self::workflow_control_reason(run);
                    match reason {
                        Some(reason) => self.status = reason,
                        None => self.input = Some(InputMode::Confirm(ConfirmAction::Cancel(id))),
                    };
                }
            }
            KeyCode::Char('p') if self.tab == Tab::PipelineRuns => {
                self.pipeline_run_action("pause").await
            }
            KeyCode::Char('u') if self.tab == Tab::PipelineRuns => {
                self.pipeline_run_action("resume").await
            }
            KeyCode::Char('x') if self.tab == Tab::PipelineRuns => {
                if let Some(run) = self.filtered_pipeline_runs().get(self.selected) {
                    let id = run.id;
                    let reason = Self::pipeline_control_reason(run);
                    match reason {
                        Some(reason) => self.status = reason,
                        None => {
                            self.input = Some(InputMode::Confirm(ConfirmAction::CancelPipeline(id)))
                        }
                    };
                }
            }
            KeyCode::Char('y') if self.tab == Tab::WorkflowRuns => self.replay().await,
            KeyCode::Char('g') if self.tab == Tab::WorkflowRuns => {
                if let Some(parent) = self
                    .filtered_runs()
                    .get(self.selected)
                    .and_then(|run| run.pipeline_run_id)
                {
                    self.jump_to_pipeline_run(parent).await;
                }
            }
            KeyCode::Char('g') if self.tab == Tab::PipelineRuns => {
                if let Some(mission_id) = self
                    .filtered_pipeline_runs()
                    .get(self.selected)
                    .and_then(|run| run.orchestration_binding_id)
                {
                    self.switch_tab(Tab::Missions);
                    self.selected = self
                        .filtered_missions()
                        .iter()
                        .position(|mission| mission.id == mission_id)
                        .unwrap_or(0);
                }
            }
            KeyCode::Char('g') if self.tab == Tab::Missions => {
                if let Some(mission_id) = self
                    .filtered_missions()
                    .get(self.selected)
                    .map(|mission| mission.id)
                {
                    match self.client.fetch_orchestration_epochs(mission_id).await {
                        Ok(epochs) => {
                            if let Some(run_id) =
                                epochs.iter().rev().find_map(|epoch| epoch.pipeline_run_id)
                            {
                                self.jump_to_pipeline_run(run_id).await;
                            } else {
                                self.status = "mission has no pipeline epoch yet".into();
                            }
                        }
                        Err(error) => self.status = format!("mission epochs unavailable: {error}"),
                    }
                }
            }
            KeyCode::Char('e') if self.tab == Tab::WorkflowRuns => {
                if let Some(run) = self.filtered_runs().get(self.selected) {
                    if let Some(parent) = run.pipeline_run_id {
                        self.status = format!("member run; use parent pipeline run {parent}");
                    } else {
                        self.input = Some(InputMode::ReplayStep {
                            run_id: run.id,
                            buffer: String::new(),
                        });
                    }
                }
            }
            KeyCode::Enter if self.tab == Tab::WorkflowRuns => {
                self.open_progress(ProgressKind::Workflow).await
            }
            KeyCode::Enter if self.tab == Tab::Missions => self.inspect_mission().await,
            KeyCode::Enter if self.tab == Tab::Components => self.inspect_component(),
            KeyCode::Enter if self.tab == Tab::Workflows => self.inspect_workflow().await,
            KeyCode::Enter if self.tab == Tab::Pipelines => self.inspect_pipeline().await,
            KeyCode::Enter if self.tab == Tab::PipelineRuns => {
                self.open_progress(ProgressKind::Pipeline).await
            }
            KeyCode::Enter if self.tab == Tab::Attention => self.inspect_approval(),
            KeyCode::Enter if self.tab == Tab::Schedules => self.inspect_schedule().await,
            KeyCode::Char('n') if self.tab == Tab::Schedules => {
                self.input = Some(InputMode::ScheduleTarget(String::new()));
            }
            KeyCode::Char('e') if self.tab == Tab::Schedules => {
                if let Some(entry) = self.schedule_entries().get(self.selected).cloned() {
                    let (pipeline, configuration) = match &entry {
                        ScheduleEntry::Workflow(trigger) => (false, &trigger.configuration),
                        ScheduleEntry::Pipeline(trigger) => (true, &trigger.configuration),
                    };
                    let cron = configuration
                        .get("cron")
                        .and_then(Value::as_str)
                        .or_else(|| {
                            configuration
                                .get("schedule")
                                .and_then(|schedule| schedule.get("recurrence"))
                                .and_then(|recurrence| recurrence.get("expression"))
                                .and_then(Value::as_str)
                        })
                        .unwrap_or("");
                    self.input = Some(InputMode::ScheduleCron {
                        pipeline,
                        owner_id: entry.owner_id(),
                        original: Some(entry.clone()),
                        buffer: cron.into(),
                    });
                }
            }
            KeyCode::Char(' ') if self.tab == Tab::Schedules => {
                if let Some(entry) = self.schedule_entries().get(self.selected).cloned() {
                    if entry.enabled() {
                        self.input =
                            Some(InputMode::Confirm(ConfirmAction::DisableSchedule(entry)));
                    } else {
                        self.set_schedule_enabled(entry, true).await;
                    }
                }
            }
            KeyCode::Enter if self.tab == Tab::Ingress => {
                if let Some(adapter) = self.adapters.get(self.selected) {
                    self.load_adapter(adapter.id).await;
                }
            }
            KeyCode::Enter if self.tab == Tab::Diagnostics => self.jump_diagnostic(),
            KeyCode::Char('n') if self.tab == Tab::Missions => {
                self.input = Some(InputMode::MissionRecipe(String::new()));
            }
            KeyCode::Char('s') if self.tab == Tab::Missions => {
                if let Some(mission) = self.filtered_missions().get(self.selected) {
                    self.input = Some(InputMode::MissionSteer {
                        mission_id: mission.id,
                        buffer: String::new(),
                    });
                }
            }
            KeyCode::Char('x') if self.tab == Tab::Missions => {
                if let Some(mission) = self.filtered_missions().get(self.selected) {
                    self.input = Some(InputMode::Confirm(ConfirmAction::CancelMission(mission.id)));
                }
            }
            KeyCode::Char(' ') if self.tab == Tab::Logs => {
                self.logs_paused = !self.logs_paused;
                self.status = if self.logs_paused {
                    "log tail paused".into()
                } else {
                    "log tail following".into()
                };
            }
            KeyCode::Char('f') if self.tab == Tab::Logs => {
                self.logs_paused = false;
                self.selected = 0;
                self.status = "log tail following".into();
            }
            KeyCode::Char(level @ ('1' | '2' | '3' | '4' | '5')) if self.tab == Tab::Logs => {
                self.log_level_filter = match level {
                    '1' => None,
                    '2' => Some("error".into()),
                    '3' => Some("warn".into()),
                    '4' => Some("info".into()),
                    _ => Some("debug".into()),
                };
                self.selected = 0;
            }
            _ => {}
        }
        self.clamp_selection();
        self.selections[self.tab.index()] = self.selected;
        Ok(false)
    }

    fn switch_tab(&mut self, tab: Tab) {
        self.selections[self.tab.index()] = self.selected;
        self.filters[self.tab.index()] = self.query.clone();
        self.tab = tab;
        self.selected = self.selections[tab.index()];
        self.query = self.filters[tab.index()].clone();
        self.clamp_selection();
    }

    async fn run_palette_command(&mut self, command: &str) {
        let command = command.trim().to_ascii_lowercase();
        if command == "refresh" || command == "r" {
            self.refresh().await;
            self.auxiliary_refreshed_at = None;
            return;
        }
        if command == "help" || command == "?" {
            self.show_help();
            return;
        }
        if let Some(tab) = Tab::ALL.iter().copied().find(|tab| {
            tab.name().to_ascii_lowercase().starts_with(&command) && !command.is_empty()
        }) {
            self.switch_tab(tab);
            return;
        }
        self.status = format!("unknown command: {command}");
    }

    async fn refresh_auxiliary(&mut self) {
        self.auxiliary_refreshed_at = Some(Instant::now());
        match self.tab {
            Tab::Schedules | Tab::Diagnostics => {
                let workflow_ids = self
                    .workflows
                    .iter()
                    .filter_map(|workflow| workflow.id)
                    .collect::<Vec<_>>();
                let pipeline_ids = self
                    .pipelines
                    .iter()
                    .filter_map(|pipeline| pipeline.id)
                    .collect::<Vec<_>>();
                let workflows = stream::iter(workflow_ids)
                    .map(|id| self.client.fetch_workflow_triggers(id))
                    .buffer_unordered(8)
                    .collect::<Vec<_>>()
                    .await;
                let pipelines = stream::iter(pipeline_ids)
                    .map(|id| self.client.fetch_pipeline_triggers(id))
                    .buffer_unordered(8)
                    .collect::<Vec<_>>()
                    .await;
                if workflows.iter().all(Result::is_ok) {
                    self.workflow_triggers = workflows
                        .into_iter()
                        .filter_map(Result::ok)
                        .flatten()
                        .filter(|trigger| trigger.kind == WorkflowTriggerKind::Cron)
                        .collect();
                } else {
                    self.status =
                        "schedule refresh failed · showing last successful workflow triggers"
                            .into();
                }
                let pipeline_values = pipelines
                    .into_iter()
                    .map(|result| {
                        result.ok().and_then(|value| {
                            serde_json::from_value::<Vec<PipelineTrigger>>(value.into()).ok()
                        })
                    })
                    .collect::<Vec<_>>();
                if pipeline_values.iter().all(Option::is_some) {
                    self.pipeline_triggers = pipeline_values
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter(|trigger| trigger.kind == WorkflowTriggerKind::Cron)
                        .collect();
                } else {
                    self.status =
                        "schedule refresh failed · showing last successful pipeline triggers"
                            .into();
                }
                if self.tab == Tab::Diagnostics {
                    let workflow_ids = self
                        .workflow_triggers
                        .iter()
                        .filter_map(|trigger| trigger.id)
                        .collect::<Vec<_>>();
                    let pipeline_ids = self
                        .pipeline_triggers
                        .iter()
                        .filter_map(|trigger| trigger.id)
                        .collect::<Vec<_>>();
                    let client = &self.client;
                    let workflow_pages =
                        stream::iter(workflow_ids.into_iter().map(|id| async move {
                            (
                                id,
                                client.fetch_workflow_trigger_firings(id, None, 20).await,
                            )
                        }))
                        .buffer_unordered(8)
                        .collect::<Vec<_>>()
                        .await;
                    let pipeline_pages =
                        stream::iter(pipeline_ids.into_iter().map(|id| async move {
                            (
                                id,
                                client.fetch_pipeline_trigger_firings(id, None, 20).await,
                            )
                        }))
                        .buffer_unordered(8)
                        .collect::<Vec<_>>()
                        .await;
                    self.skipped_schedules = workflow_pages
                        .into_iter()
                        .chain(pipeline_pages)
                        .filter_map(|(id, result)| result.ok().map(|page| (id, page.items)))
                        .filter_map(|(id, items)| {
                            let count = items
                                .iter()
                                .filter(|item| {
                                    item.outcome.contains("skipped")
                                        || item.outcome == "schedule_excluded"
                                })
                                .map(|item| item.slot_count)
                                .sum::<i64>();
                            (count > 0).then_some((id, count))
                        })
                        .collect();
                }
            }
            _ => {}
        }
        if matches!(self.tab, Tab::Ingress | Tab::Diagnostics) {
            if let Ok(adapters) = self.client.fetch_orchestration_adapters().await {
                self.adapters = adapters;
            }
            if let Ok(health) = self.client.fetch_orchestration_adapter_summaries().await {
                self.adapter_health = health;
            }
        }
        self.clamp_selection();
    }

    async fn inspect_schedule(&mut self) {
        let Some(entry) = self.schedule_entries().get(self.selected).cloned() else {
            return;
        };
        let Some(id) = entry.id() else { return };
        let result = match entry {
            ScheduleEntry::Workflow(_) => {
                self.client
                    .fetch_workflow_trigger_firings(id, None, 50)
                    .await
            }
            ScheduleEntry::Pipeline(_) => {
                self.client
                    .fetch_pipeline_trigger_firings(id, None, 50)
                    .await
            }
        };
        match result {
            Ok(page) => {
                self.schedule_next_cursor = page.next_cursor.clone();
                self.schedule_firings = page.items.clone();
                self.schedule_detail = Some(entry);
                let mut lines = vec![format!(
                    "Trigger {id} · j/k scroll · o open top firing's run"
                )];
                lines.extend(page.items.iter().map(Self::firing_line));
                if page.next_cursor.is_some() {
                    lines.push("n: older decisions".into());
                }
                self.set_inspection("Schedule history".into(), lines, &page);
            }
            Err(error) => self.status = format!("schedule history unavailable: {error}"),
        }
    }

    fn firing_line(record: &TriggerFiringRecord) -> String {
        let slot_time = |slot: &str| {
            slot.parse::<i64>()
                .ok()
                .and_then(|seconds| chrono::DateTime::<chrono::Utc>::from_timestamp(seconds, 0))
                .map_or_else(|| slot.to_string(), |time| time.to_rfc3339())
        };
        format!(
            "{} · {} ({}) · {} slot(s) {}..{} · run {}",
            record.created_at,
            record.outcome,
            record.reason,
            record.slot_count,
            slot_time(&record.first_slot),
            slot_time(&record.last_slot),
            record
                .run_id
                .map_or_else(|| "none".into(), |id| id.to_string())
        )
    }

    async fn load_more_schedule_history(&mut self) {
        let (Some(entry), Some(cursor)) = (
            self.schedule_detail.clone(),
            self.schedule_next_cursor.clone(),
        ) else {
            return;
        };
        let Some(id) = entry.id() else { return };
        let result = match entry {
            ScheduleEntry::Workflow(_) => {
                self.client
                    .fetch_workflow_trigger_firings(id, Some(&cursor), 50)
                    .await
            }
            ScheduleEntry::Pipeline(_) => {
                self.client
                    .fetch_pipeline_trigger_firings(id, Some(&cursor), 50)
                    .await
            }
        };
        match result {
            Ok(page) => {
                self.schedule_next_cursor = page.next_cursor.clone();
                self.schedule_firings.extend(page.items.iter().cloned());
                if let Some((_, lines)) = &mut self.detail {
                    lines.retain(|line| line != "n: older decisions");
                    lines.extend(page.items.iter().map(Self::firing_line));
                    if page.next_cursor.is_some() {
                        lines.push("n: older decisions".into());
                    }
                }
            }
            Err(error) => self.status = format!("older schedule history unavailable: {error}"),
        }
    }

    async fn load_adapter(&mut self, id: uuid::Uuid) {
        let (deliveries, attempts) = tokio::join!(
            self.client.fetch_orchestration_adapter_deliveries(id),
            self.client.fetch_orchestration_adapter_attempts(id),
        );
        match deliveries {
            Ok(deliveries) => {
                self.adapter_deliveries = deliveries;
                self.adapter_attempts = attempts.unwrap_or_default();
                self.active_adapter = Some(id);
                self.selected = 0;
            }
            Err(error) => self.status = format!("adapter deliveries unavailable: {error}"),
        }
    }

    fn choose_schedule_target(&mut self, query: &str) {
        let query = query.trim();
        let workflows = self
            .workflows
            .iter()
            .filter(|workflow| {
                workflow.id.is_some()
                    && (workflow.name.eq_ignore_ascii_case(query)
                        || workflow.id.is_some_and(|id| id.to_string() == query))
            })
            .filter_map(|workflow| workflow.id.map(|id| (false, id)));
        let pipelines = self
            .pipelines
            .iter()
            .filter(|pipeline| {
                pipeline.id.is_some()
                    && (pipeline.name.eq_ignore_ascii_case(query)
                        || pipeline.id.is_some_and(|id| id.to_string() == query))
            })
            .filter_map(|pipeline| pipeline.id.map(|id| (true, id)));
        let matches = workflows.chain(pipelines).collect::<Vec<_>>();
        if matches.len() == 1 {
            let (pipeline, owner_id) = matches[0];
            self.input = Some(InputMode::ScheduleCron {
                pipeline,
                owner_id,
                original: None,
                buffer: String::new(),
            });
        } else {
            self.status = if matches.is_empty() {
                "no matching workflow or pipeline".into()
            } else {
                "ambiguous owner; enter its UUID".into()
            };
            self.input = Some(InputMode::ScheduleTarget(query.into()));
        }
    }

    async fn save_schedule(
        &mut self,
        pipeline: bool,
        owner_id: uuid::Uuid,
        original: Option<ScheduleEntry>,
        expression: &str,
    ) {
        let expression = expression.trim();
        let schedule = runinator_models::schedules::ScheduleSpec {
            recurrence: runinator_models::schedules::ScheduleRecurrence::Cron {
                expression: expression.into(),
            },
            timezone: "UTC".into(),
            duration_seconds: 0,
        };
        if let Err(error) = runinator_scheduling::validate(&schedule) {
            self.status = format!("invalid cron expression: {error}");
            self.input = Some(InputMode::ScheduleCron {
                pipeline,
                owner_id,
                original,
                buffer: expression.into(),
            });
            return;
        }
        let mut config = original
            .as_ref()
            .map(|entry| match entry {
                ScheduleEntry::Workflow(trigger) => {
                    serde_json::to_value(&trigger.configuration).unwrap_or_default()
                }
                ScheduleEntry::Pipeline(trigger) => {
                    serde_json::to_value(&trigger.configuration).unwrap_or_default()
                }
            })
            .unwrap_or_else(|| serde_json::json!({}));
        if config.get("schedule").is_some() {
            config["schedule"]["recurrence"]["expression"] = serde_json::json!(expression);
        } else {
            config["cron"] = serde_json::json!(expression);
        }
        let configuration: Value = match serde_json::from_value(config) {
            Ok(value) => value,
            Err(error) => {
                self.status = format!("schedule configuration invalid: {error}");
                return;
            }
        };
        if pipeline {
            let mut trigger = match original {
                Some(ScheduleEntry::Pipeline(trigger)) => trigger,
                _ => PipelineTrigger {
                    id: None,
                    pipeline_id: owner_id,
                    kind: WorkflowTriggerKind::Cron,
                    enabled: true,
                    configuration: serde_json::json!({}).into(),
                    next_execution: None,
                    blackout_start: None,
                    blackout_end: None,
                    metadata: serde_json::json!({}).into(),
                    created_at: None,
                    updated_at: None,
                },
            };
            trigger.configuration = configuration;
            trigger.next_execution = None;
            let value: Value = serde_json::to_value(&trigger).unwrap_or_default().into();
            self.status = match self
                .client
                .apply_pipeline_trigger(owner_id, trigger.id, &value)
                .await
            {
                Ok(_) => "pipeline schedule saved".into(),
                Err(error) => format!("pipeline schedule save failed: {error}"),
            };
        } else {
            let mut trigger = match original {
                Some(ScheduleEntry::Workflow(trigger)) => trigger,
                _ => WorkflowTrigger {
                    id: None,
                    workflow_id: owner_id,
                    kind: WorkflowTriggerKind::Cron,
                    enabled: true,
                    configuration: serde_json::json!({}).into(),
                    next_execution: None,
                    blackout_start: None,
                    blackout_end: None,
                    metadata: serde_json::json!({}).into(),
                    created_at: None,
                    updated_at: None,
                },
            };
            trigger.configuration = configuration;
            trigger.next_execution = None;
            self.status = match self.client.upsert_workflow_trigger(&trigger).await {
                Ok(_) => "workflow schedule saved".into(),
                Err(error) => format!("workflow schedule save failed: {error}"),
            };
        }
        self.auxiliary_refreshed_at = None;
        self.refresh_auxiliary().await;
    }

    async fn set_schedule_enabled(&mut self, entry: ScheduleEntry, enabled: bool) {
        self.status = match entry {
            ScheduleEntry::Workflow(mut trigger) => {
                trigger.enabled = enabled;
                match self.client.upsert_workflow_trigger(&trigger).await {
                    Ok(_) => format!(
                        "workflow schedule {}",
                        if enabled { "enabled" } else { "disabled" }
                    ),
                    Err(error) => format!("schedule update failed: {error}"),
                }
            }
            ScheduleEntry::Pipeline(mut trigger) => {
                trigger.enabled = enabled;
                let value: Value = serde_json::to_value(&trigger).unwrap_or_default().into();
                match self
                    .client
                    .apply_pipeline_trigger(trigger.pipeline_id, trigger.id, &value)
                    .await
                {
                    Ok(_) => format!(
                        "pipeline schedule {}",
                        if enabled { "enabled" } else { "disabled" }
                    ),
                    Err(error) => format!("schedule update failed: {error}"),
                }
            }
        };
        self.auxiliary_refreshed_at = None;
        self.refresh_auxiliary().await;
    }

    async fn apply_run_filter(&mut self, pipeline: bool, source: &str) {
        let mut request = if pipeline {
            self.pipeline_page_request.clone()
        } else {
            self.workflow_page_request.clone()
        };
        request.status = None;
        request.created_from = None;
        request.created_to = None;
        request.cursor = None;
        for part in source.split_whitespace() {
            let Some((key, value)) = part.split_once('=') else {
                self.status = format!("invalid filter term: {part}");
                self.input = Some(InputMode::RunFilter {
                    pipeline,
                    buffer: source.into(),
                });
                return;
            };
            match key {
                "status" => {
                    if value != "all"
                        && runinator_models::workflows::WorkflowStatus::try_from(value).is_err()
                    {
                        self.status = format!("unknown run status: {value}");
                        self.input = Some(InputMode::RunFilter {
                            pipeline,
                            buffer: source.into(),
                        });
                        return;
                    }
                    request.status = (value != "all").then(|| value.to_string());
                }
                "from" | "to" => {
                    let Some(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
                    else {
                        self.status = format!("invalid date: {value}; use YYYY-MM-DD");
                        self.input = Some(InputMode::RunFilter {
                            pipeline,
                            buffer: source.into(),
                        });
                        return;
                    };
                    let time = if key == "to" {
                        date.and_hms_opt(23, 59, 59)
                    } else {
                        date.and_hms_opt(0, 0, 0)
                    };
                    let Some(time) = time else {
                        self.status = format!("invalid date: {value}");
                        self.input = Some(InputMode::RunFilter {
                            pipeline,
                            buffer: source.into(),
                        });
                        return;
                    };
                    let timestamp = time.and_utc().timestamp();
                    if key == "to" {
                        request.created_to = Some(timestamp);
                    } else {
                        request.created_from = Some(timestamp);
                    }
                }
                "order" if value == "asc" || value == "desc" => {
                    request.descending = value == "desc"
                }
                _ => {
                    self.status = format!("unknown filter: {key}");
                    self.input = Some(InputMode::RunFilter {
                        pipeline,
                        buffer: source.into(),
                    });
                    return;
                }
            }
        }
        if request
            .created_from
            .zip(request.created_to)
            .is_some_and(|(from, to)| from > to)
        {
            self.status = "from date must be at or before to date".into();
            self.input = Some(InputMode::RunFilter {
                pipeline,
                buffer: source.into(),
            });
            return;
        }
        if pipeline {
            self.pipeline_page_request = request;
            self.pipeline_previous.clear();
            self.pipeline_history = true;
        } else {
            self.workflow_page_request = request;
            self.workflow_previous.clear();
            self.workflow_history = true;
        }
        self.load_run_page(pipeline).await;
    }

    async fn load_run_page(&mut self, pipeline: bool) {
        if pipeline {
            let mut request = self.pipeline_page_request.clone();
            for _ in 0..10 {
                match self.client.fetch_pipeline_runs_page(&request).await {
                    Ok(page) if page.items.is_empty() && page.next_cursor.is_some() => {
                        request.cursor = page.next_cursor
                    }
                    Ok(page) => {
                        self.pipeline_page_request.cursor = request.cursor;
                        self.pipeline_page = Some(page);
                        self.selected = 0;
                        self.status = "pipeline run page loaded".into();
                        return;
                    }
                    Err(error) => {
                        self.status = format!("pipeline run search failed: {error}");
                        return;
                    }
                }
            }
        } else {
            let mut request = self.workflow_page_request.clone();
            for _ in 0..10 {
                match self.client.fetch_workflow_runs_page(&request).await {
                    Ok(page) if page.items.is_empty() && page.next_cursor.is_some() => {
                        request.cursor = page.next_cursor
                    }
                    Ok(page) => {
                        self.workflow_page_request.cursor = request.cursor;
                        self.workflow_page = Some(page);
                        self.selected = 0;
                        self.status = "workflow run page loaded".into();
                        return;
                    }
                    Err(error) => {
                        self.status = format!("workflow run search failed: {error}");
                        return;
                    }
                }
            }
        }
        self.status = "no visible runs in the next ten pages; narrow the filter".into();
    }

    async fn next_run_page(&mut self, pipeline: bool) {
        let next = if pipeline {
            self.pipeline_page
                .as_ref()
                .and_then(|page| page.next_cursor.clone())
        } else {
            self.workflow_page
                .as_ref()
                .and_then(|page| page.next_cursor.clone())
        };
        let Some(next) = next else {
            self.status = "no more run pages".into();
            return;
        };
        if pipeline {
            self.pipeline_previous
                .push(self.pipeline_page_request.cursor.clone());
            self.pipeline_page_request.cursor = Some(next);
        } else {
            self.workflow_previous
                .push(self.workflow_page_request.cursor.clone());
            self.workflow_page_request.cursor = Some(next);
        }
        self.load_run_page(pipeline).await;
    }

    async fn previous_run_page(&mut self, pipeline: bool) {
        let previous = if pipeline {
            self.pipeline_previous.pop()
        } else {
            self.workflow_previous.pop()
        };
        let Some(previous) = previous else {
            self.status = "already at first run page".into();
            return;
        };
        if pipeline {
            self.pipeline_page_request.cursor = previous;
        } else {
            self.workflow_page_request.cursor = previous;
        }
        self.load_run_page(pipeline).await;
    }

    async fn jump_to_pipeline_run(&mut self, id: uuid::Uuid) {
        match self.client.fetch_pipeline_run(id).await {
            Ok(detail) => {
                self.pipeline_history = true;
                self.pipeline_page = Some(RunPage {
                    items: vec![detail.run],
                    next_cursor: None,
                });
                self.switch_tab(Tab::PipelineRuns);
                self.selected = 0;
            }
            Err(error) => self.status = format!("pipeline run unavailable: {error}"),
        }
    }

    pub(super) async fn refresh(&mut self) {
        let log_query = RuntimeLogQuery {
            text: (!self.query.is_empty()).then(|| self.query.clone()),
            level: self.log_level_filter.clone(),
            limit: Some(500),
            ..Default::default()
        };
        let refreshed = tokio::time::timeout(Duration::from_secs(4), async {
            tokio::join!(
                self.client.fetch_workflows(),
                self.client.fetch_workflow_runs(None, None),
                self.client.fetch_nodes(),
                self.client.fetch_replicas(None, None),
                self.client.fetch_runtime_logs(&log_query),
                self.client
                    .fetch_orchestrations_filtered(OrchestrationListQuery {
                        scope_prefix: Some("mission."),
                        limit: Some(200),
                        ..Default::default()
                    }),
                self.client.fetch_approvals(None),
                self.client.fetch_pipelines(),
                self.client.fetch_pipeline_runs(None),
                self.client.fetch_system_profile(),
            )
        })
        .await;
        let Ok((
            workflows,
            runs,
            groups,
            replicas,
            logs,
            missions,
            approvals,
            pipelines,
            pipeline_runs,
            profile,
        )) = refreshed
        else {
            self.status =
                "connection timed out · showing last successful data · reconnecting".into();
            return;
        };
        let mut failures = Vec::new();
        let mut successes = 0;
        match workflows {
            Ok(value) => {
                self.workflows = value;
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match runs {
            Ok(value) => {
                self.runs = value;
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match groups {
            Ok(value) => {
                self.groups = value;
                successes += 1;
            }
            Err(error) => {
                if self.supports(RuntimeCapability::ReplicaScaling) {
                    failures.push(error.to_string());
                }
            }
        }
        match replicas {
            Ok(value) => {
                self.replicas = Some(value);
                successes += 1;
            }
            Err(error) => {
                if self.supports(RuntimeCapability::ReplicaObservation) {
                    failures.push(error.to_string());
                }
            }
        }
        match logs {
            Ok(value) => {
                if !self.logs_paused {
                    self.logs = value.records;
                }
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match missions {
            Ok(value) => {
                self.missions = value;
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match approvals {
            Ok(value) => {
                self.approvals = value;
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match pipelines {
            Ok(value) => {
                self.mission_recipes = value
                    .iter()
                    .filter(|pipeline| {
                        pipeline.metadata.get("mission_authoring").is_some()
                            && pipeline
                                .metadata
                                .get("ingress")
                                .and_then(|value| value.get("scope"))
                                .and_then(Value::as_str)
                                .is_some_and(|scope| scope.starts_with("mission."))
                    })
                    .cloned()
                    .collect();
                self.pipelines = value;
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match pipeline_runs {
            Ok(value) => {
                self.pipeline_runs = value;
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        match profile {
            Ok(value) => {
                self.system_profile = Some(value);
                successes += 1;
            }
            Err(error) => failures.push(error.to_string()),
        }
        if successes > 0 {
            self.refreshed_at = Some(Instant::now());
        }
        self.status = if failures.is_empty() {
            "connected".into()
        } else {
            format!("{} refresh error(s): {}", failures.len(), failures[0])
        };
        self.clamp_selection();
    }

    pub(super) fn refresh_local(&mut self) {
        let Some(path) = &self.local_path else { return };
        match read_local_snapshot(path) {
            Ok(snapshot) => self.local_snapshot = Some(snapshot),
            Err(error) => {
                if self.local_snapshot.is_none() {
                    self.status = format!("waiting for local dashboard snapshot: {error}");
                }
            }
        }
    }

    fn supports(&self, capability: RuntimeCapability) -> bool {
        self.system_profile
            .as_ref()
            .is_none_or(|profile| profile.capabilities.contains(&capability))
    }

    pub(super) async fn launch_json(&mut self, source: &str) {
        let Some(workflow) = self.filtered_workflows().get(self.selected).copied() else {
            return;
        };
        let Some(id) = workflow.id else {
            self.status = "selected workflow has no id".into();
            return;
        };
        let parameters = match serde_json::from_str::<serde_json::Value>(source) {
            Ok(value) => Value::from(value),
            Err(error) => {
                self.status = format!("invalid input JSON: {error}");
                return;
            }
        };
        match self.client.create_workflow_run(id, parameters).await {
            Ok(run) => {
                self.status = format!("started run {}", run.id);
                self.tab = Tab::WorkflowRuns;
                self.refresh().await;
            }
            Err(error) => self.status = format!("launch failed: {error}"),
        }
    }

    pub(super) async fn launch_form(&mut self, form: LaunchForm) {
        let (workflow_id, parameters, run_name) = match form.finish() {
            Ok(value) => value,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        let result = match run_name {
            Some(name) => {
                self.client
                    .create_named_workflow_run(workflow_id, parameters, name)
                    .await
            }
            None => {
                self.client
                    .create_workflow_run(workflow_id, parameters)
                    .await
            }
        };
        match result {
            Ok(run) => {
                self.status = format!("started run {}", run.id);
                self.tab = Tab::WorkflowRuns;
                self.refresh().await;
            }
            Err(error) => self.status = format!("launch failed: {error}"),
        }
    }

    fn is_mission_recipe(pipeline: &Pipeline) -> bool {
        pipeline.metadata.get("mission_authoring").is_some()
            && pipeline
                .metadata
                .get("ingress")
                .and_then(|value| value.get("scope"))
                .and_then(Value::as_str)
                .is_some_and(|scope| scope.starts_with("mission."))
    }

    pub(super) async fn launch_pipeline_json(&mut self, source: &str) {
        let Some(pipeline) = self.filtered_pipelines().get(self.selected).copied() else {
            return;
        };
        if Self::is_mission_recipe(pipeline) {
            self.status = "mission recipes use the guided ingress form (n)".into();
            return;
        }
        let Some(id) = pipeline.id else {
            self.status = "selected pipeline has no id".into();
            return;
        };
        let parameters = match serde_json::from_str::<serde_json::Value>(source) {
            Ok(serde_json::Value::Object(values)) => Value::from(serde_json::Value::Object(values)),
            Ok(_) => {
                self.status = "pipeline input must be a JSON object".into();
                return;
            }
            Err(error) => {
                self.status = format!("invalid pipeline input: {error}");
                return;
            }
        };
        self.start_pipeline(id, parameters).await;
    }

    pub(super) async fn launch_pipeline_form(&mut self, form: PipelineLaunchForm) {
        let (id, parameters) = form.finish();
        self.start_pipeline(id, parameters).await;
    }

    async fn start_pipeline(&mut self, id: uuid::Uuid, parameters: Value) {
        match self.client.create_pipeline_run(id, parameters).await {
            Ok(run) => {
                self.status = format!("started pipeline run {}", run.id);
                self.tab = Tab::PipelineRuns;
                self.refresh().await;
            }
            Err(error) => self.status = format!("pipeline launch failed: {error}"),
        }
    }

    async fn toggle_workflow(&mut self) {
        let Some(workflow) = self.filtered_workflows().get(self.selected).copied() else {
            return;
        };
        let Some(id) = workflow.id else {
            self.status = "selected workflow has no id".into();
            return;
        };
        if workflow.enabled {
            self.input = Some(InputMode::Confirm(ConfirmAction::DisableWorkflow(id)));
            return;
        }
        self.set_workflow_enabled(id, true).await;
    }

    async fn set_workflow_enabled(&mut self, id: uuid::Uuid, enabled: bool) {
        let mut workflow = match self.client.fetch_workflow(id).await {
            Ok(workflow) => workflow,
            Err(error) => {
                self.status = format!("workflow refresh failed: {error}");
                return;
            }
        };
        workflow.enabled = enabled;
        self.status = match self.client.upsert_workflow(&workflow).await {
            Ok(_) => format!("workflow {}", if enabled { "enabled" } else { "disabled" }),
            Err(error) => format!("workflow update failed: {error}"),
        };
        self.refresh().await;
    }

    async fn toggle_pipeline(&mut self) {
        let Some(pipeline) = self.filtered_pipelines().get(self.selected).copied() else {
            return;
        };
        let Some(id) = pipeline.id else {
            self.status = "selected pipeline has no id".into();
            return;
        };
        if pipeline.enabled {
            self.input = Some(InputMode::Confirm(ConfirmAction::DisablePipeline(id)));
            return;
        }
        self.set_pipeline_enabled(id, true).await;
    }

    async fn set_pipeline_enabled(&mut self, id: uuid::Uuid, enabled: bool) {
        self.status = match self.client.set_pipeline_enabled(id, enabled).await {
            Ok(_) => format!("pipeline {}", if enabled { "enabled" } else { "disabled" }),
            Err(error) => format!("pipeline update failed: {error}"),
        };
        self.refresh().await;
    }

    fn workflow_control_reason(run: &WorkflowRun) -> Option<String> {
        if let Some(parent) = run.pipeline_run_id {
            return Some(format!("member run; control parent pipeline run {parent}"));
        }
        run.status
            .is_terminal()
            .then(|| "terminal run has no direct controls".into())
    }

    fn pipeline_control_reason(run: &PipelineRun) -> Option<String> {
        if let Some(mission) = run.orchestration_binding_id {
            return Some(format!(
                "mission-managed epoch; control mission {mission} in Missions"
            ));
        }
        run.status
            .is_terminal()
            .then(|| "terminal run has no direct controls".into())
    }

    async fn pipeline_run_action(&mut self, action: &str) {
        let Some(run) = self.filtered_pipeline_runs().get(self.selected).copied() else {
            return;
        };
        if let Some(reason) = Self::pipeline_control_reason(run) {
            self.status = reason;
            return;
        }
        let id = run.id;
        let result = match action {
            "pause" => self.client.pause_pipeline_run(id).await,
            _ => self.client.resume_pipeline_run(id).await,
        };
        self.status = match result {
            Ok(_) => format!("{action} accepted for pipeline run {id}"),
            Err(error) => format!("{action} failed: {error}"),
        };
        self.refresh().await;
    }

    pub(super) fn select_mission_recipe(&mut self, query: &str) {
        let query = query.trim().to_lowercase();
        let matches = self
            .mission_recipes
            .iter()
            .filter(|pipeline| {
                query.is_empty()
                    || pipeline.name.to_lowercase().contains(&query)
                    || pipeline
                        .key
                        .as_deref()
                        .is_some_and(|key| key.to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();
        let Some(pipeline) = matches.first() else {
            self.status = "no matching mission recipe".into();
            return;
        };
        if matches.len() > 1 {
            self.status = format!(
                "{} recipes match; enter a more specific name",
                matches.len()
            );
            self.input = Some(InputMode::MissionRecipe(query));
            return;
        }
        match MissionLaunchForm::new(pipeline) {
            Ok(form) => self.input = Some(InputMode::MissionLaunchForm(form)),
            Err(error) => self.status = error,
        }
    }

    pub(super) async fn launch_mission(&mut self, form: MissionLaunchForm) {
        let (pipeline_id, request) = match form.finish() {
            Ok(value) => value,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        match self.client.ingress_pipeline(pipeline_id, &request).await {
            Ok(response) => {
                self.status = response.orchestration_binding_id.map_or_else(
                    || "mission admitted".into(),
                    |id| format!("started mission {id}"),
                );
                self.refresh().await;
            }
            Err(error) => self.status = format!("mission launch failed: {error}"),
        }
    }

    pub(super) async fn run_action(&mut self, action: &str) {
        let Some(run) = self.filtered_runs().get(self.selected).copied() else {
            return;
        };
        if let Some(reason) = Self::workflow_control_reason(run) {
            self.status = reason;
            return;
        }
        let result = match action {
            "pause" => self.client.pause_workflow_run(run.id).await,
            "resume" => self.client.resume_workflow_run(run.id).await,
            _ => self.client.cancel_workflow_run(run.id).await,
        };
        self.status = match result {
            Ok(_) => format!("{action} accepted for {}", run.id),
            Err(error) => format!("{action} failed: {error}"),
        };
        self.refresh().await;
    }

    pub(super) async fn replay(&mut self) {
        let Some(run) = self.filtered_runs().get(self.selected).copied() else {
            return;
        };
        if let Some(parent) = run.pipeline_run_id {
            self.status = format!("member run; use parent pipeline run {parent}");
            return;
        }
        self.replay_from(run.id, None).await;
    }

    pub(super) async fn replay_from(&mut self, run_id: uuid::Uuid, from_step_id: Option<String>) {
        if let Some(run) = self.runs.iter().find(|run| run.id == run_id)
            && let Some(parent) = run.pipeline_run_id
        {
            self.status = format!("member run; use parent pipeline run {parent}");
            return;
        }
        let plan = match self
            .client
            .workflow_replay_plan(run_id, from_step_id.as_deref())
            .await
        {
            Ok(plan) => plan,
            Err(error) => {
                self.status = format!("replay review failed: {error}");
                return;
            }
        };
        if plan.verdict == ReplayVerdict::Blocked {
            self.status = format!("replay blocked: {}", plan.reasons.join("; "));
            return;
        }
        let options = ReplayOptions {
            plan_fingerprint: Some(plan.plan_fingerprint),
            acknowledge_review: plan.verdict == ReplayVerdict::Review,
            from_step_id,
        };
        if plan.verdict == ReplayVerdict::Review {
            let summary = plan
                .reasons
                .iter()
                .chain(plan.actions.iter().map(|action| &action.reason))
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ");
            self.input = Some(InputMode::Confirm(ConfirmAction::Replay {
                run_id,
                options,
                summary,
            }));
            return;
        }
        self.status = match self
            .client
            .replay_workflow_run_reviewed(run_id, &options)
            .await
        {
            Ok(replayed) => format!("replay started as {}", replayed.id),
            Err(error) => format!("replay failed: {error}"),
        };
        self.refresh().await;
    }

    pub(super) async fn scale(&mut self, direction: i32) {
        let local_count = self
            .local_snapshot
            .as_ref()
            .map_or(0, |value| value.components.len());
        let Some(group_index) = self.selected.checked_sub(local_count) else {
            self.status = "local embedded components are observed through their host".into();
            return;
        };
        let Some(group) = self.filtered_groups().get(group_index).copied() else {
            return;
        };
        if !group.manageable {
            self.status = format!("{} is read-only", group.name);
            return;
        }
        let desired = if direction > 0 {
            group.desired.saturating_add(1)
        } else {
            group.desired.saturating_sub(1).max(group.min_desired)
        };
        let request = ScaleNodesRequest {
            backend: group.backend,
            kind: group.kind,
            desired,
            spec: NodeSpec {
                group: Some(group.name.clone()),
                ..Default::default()
            },
        };
        if direction < 0 {
            self.input = Some(InputMode::Confirm(ConfirmAction::ScaleDown {
                request,
                name: group.name.clone(),
            }));
            return;
        }
        self.status = match self.client.scale_nodes(&request).await {
            Ok(value) => format!("{} desired count is {}", value.name, value.desired),
            Err(error) => format!("scale failed: {error}"),
        };
        self.refresh().await;
    }

    pub(super) async fn confirm(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::Cancel(run_id) => {
                if let Some(run) = self.runs.iter().find(|run| run.id == run_id)
                    && let Some(reason) = Self::workflow_control_reason(run)
                {
                    self.status = reason;
                    return;
                }
                self.status = match self.client.cancel_workflow_run(run_id).await {
                    Ok(_) => format!("cancel accepted for {run_id}"),
                    Err(error) => format!("cancel failed: {error}"),
                };
            }
            ConfirmAction::CancelPipeline(id) => {
                if let Some(run) = self.pipeline_runs.iter().find(|run| run.id == id)
                    && let Some(reason) = Self::pipeline_control_reason(run)
                {
                    self.status = reason;
                    return;
                }
                self.status = match self.client.cancel_pipeline_run(id).await {
                    Ok(_) => format!("cancel accepted for pipeline run {id}"),
                    Err(error) => format!("pipeline cancel failed: {error}"),
                };
            }
            ConfirmAction::DisableWorkflow(id) => self.set_workflow_enabled(id, false).await,
            ConfirmAction::DisablePipeline(id) => self.set_pipeline_enabled(id, false).await,
            ConfirmAction::ScaleDown { request, .. } => {
                self.status = match self.client.scale_nodes(&request).await {
                    Ok(value) => format!("{} desired count is {}", value.name, value.desired),
                    Err(error) => format!("scale failed: {error}"),
                };
            }
            ConfirmAction::Replay {
                run_id, options, ..
            } => {
                // The options contain the reviewed fingerprint. A changed plan is rejected by the
                // server, forcing the operator to refresh and review the new plan.
                self.status = match self
                    .client
                    .replay_workflow_run_reviewed(run_id, &options)
                    .await
                {
                    Ok(replayed) => format!("replay started as {}", replayed.id),
                    Err(error) => format!("replay failed: {error}"),
                };
            }
            ConfirmAction::CancelMission(mission_id) => {
                self.status = match self
                    .client
                    .send_orchestration_intent(
                        mission_id,
                        "cancel",
                        Value::Null,
                        "cancelled from the operations console",
                        &uuid::Uuid::now_v7().to_string(),
                    )
                    .await
                {
                    Ok(_) => format!("cancel accepted for mission {mission_id}"),
                    Err(error) => format!("mission cancel failed: {error}"),
                };
            }
            ConfirmAction::DeliveryDecision {
                adapter_id,
                delivery_id,
                decision,
            } => {
                self.status = match self
                    .client
                    .decide_orchestration_adapter_delivery(adapter_id, delivery_id, &decision)
                    .await
                {
                    Ok(_) => format!("{decision} accepted for delivery {delivery_id}"),
                    Err(error) => format!("delivery decision failed: {error}"),
                };
                self.load_adapter(adapter_id).await;
            }
            ConfirmAction::DisableSchedule(entry) => self.set_schedule_enabled(entry, false).await,
        }
        self.refresh().await;
    }

    pub(super) async fn inspect_mission(&mut self) {
        let Some(mission_id) = self
            .filtered_missions()
            .get(self.selected)
            .map(|item| item.id)
        else {
            return;
        };
        self.status = format!("loading mission {mission_id}");
        let (mission, epochs, evidence, operations) = tokio::join!(
            self.client.fetch_orchestration(mission_id),
            self.client.fetch_orchestration_epochs(mission_id),
            self.client.fetch_orchestration_evidence(mission_id),
            self.client.fetch_orchestration_operations(mission_id),
        );
        let epoch_count = epochs.as_ref().map_or(0, Vec::len);
        let evidence_count = evidence.as_ref().map_or(0, Vec::len);
        let mut lines = Vec::new();
        append_json(&mut lines, "mission", mission);
        append_json(&mut lines, "epochs", epochs);
        append_json(&mut lines, "evidence", evidence);
        append_json(&mut lines, "operations", operations);
        self.detail = Some((
            format!(" Mission {mission_id} · F2 JSON · Esc closes "),
            vec![
                format!("Mission: {mission_id}"),
                format!(
                    "Status: {}",
                    self.filtered_missions()
                        .iter()
                        .find(|item| item.id == mission_id)
                        .map(|item| item.status.as_str())
                        .unwrap_or("unknown")
                ),
                format!("Epochs: {epoch_count}"),
                format!("Evidence entries: {evidence_count}"),
                String::new(),
                "Use F2 for complete mission, epoch, evidence, and operations data.".into(),
            ],
        ));
        self.detail_json = Some(lines);
        self.detail_raw = false;
        self.detail_scroll = 0;
        self.status = "mission detail loaded".into();
    }

    pub(super) async fn resolve_approval(&mut self, approved: bool) {
        let approvals = self.filtered_approvals();
        let Some(approval) = approvals.get(self.selected) else {
            return;
        };
        let effect_id = approval
            .get("effect_id")
            .and_then(|value| value.as_str())
            .and_then(|value| uuid::Uuid::parse_str(value).ok());
        let Some(effect_id) = effect_id else {
            self.status = "selected approval has no valid effect id".into();
            return;
        };
        self.status = match self
            .client
            .settle_approval_effect(
                effect_id,
                approved,
                Some(
                    if approved {
                        "approved from the operations console"
                    } else {
                        "rejected from the operations console"
                    }
                    .into(),
                ),
                None,
            )
            .await
        {
            Ok(_) => format!(
                "{} approval {effect_id}",
                if approved { "accepted" } else { "rejected" }
            ),
            Err(error) => format!("approval action failed: {error}"),
        };
        self.refresh().await;
    }

    async fn open_progress(&mut self, kind: ProgressKind) {
        let id = match kind {
            ProgressKind::Workflow => self.filtered_runs().get(self.selected).map(|run| run.id),
            ProgressKind::Pipeline => self
                .filtered_pipeline_runs()
                .get(self.selected)
                .map(|run| run.id),
        };
        let Some(id) = id else { return };
        self.status = format!("loading progress for {id}");
        match tokio::time::timeout(
            Duration::from_secs(4),
            RunProgress::load(&self.client, id, kind),
        )
        .await
        {
            Ok(Ok(progress)) => {
                self.progress = Some(progress);
                self.status = format!("progress loaded for {id}");
            }
            Ok(Err(error)) => self.status = format!("progress unavailable: {error}"),
            Err(_) => self.status = "progress request timed out".into(),
        }
    }

    fn show_help(&mut self) {
        self.detail = Some((
            " Keyboard help ".into(),
            vec![
                "Tab / Shift-Tab or ← / →: switch named views (also works on narrow terminals)".into(),
                "j / k or ↑ / ↓: select an item".into(),
                ": command palette; view title shows selection and total items".into(),
                "Enter: inspect the selected item; F2: toggle complete JSON when available".into(),
                "/: search; r: refresh; q / Esc: close".into(),
                "Workflows: n guided launch, F2 advanced JSON launch, e enable/disable".into(),
                "Pipelines: n guided launch (mission recipes use ingress), F2 advanced JSON, e enable/disable".into(),
                "Components: + / - scale a manageable group".into(),
                "Workflow/Pipeline Runs: h paginated history; f status/date/sort filter; n/b pages; Enter progress".into(),
                "Workflow/Pipeline Runs: p pause, u resume, x cancel".into(),
                "Workflow Runs: y replay, e replay from step; member runs use their parent pipeline".into(),
                "Progress: g graph, t Gantt, s summary, F2 JSON, Enter investigate node/effect".into(),
                "Investigation: 1-9 choose artifact, d destination and overwrite prompt, Esc graph".into(),
                "Mission-managed pipeline epochs use Missions for controls".into(),
                "Missions: n launch, s steer, x cancel".into(),
                "Attention: a approve, r reject".into(),
                "Schedules: n new cron, e edit cron, Space enable/disable, Enter history, o linked run".into(),
                "Ingress: Enter deliveries, o poll attempts, p poll status, a/t/d available decisions".into(),
                "Diagnostics: Enter jumps to the source of an issue".into(),
                "Logs: 1-5 level, Space pause, f follow".into(),
            ],
        ));
        self.detail_json = None;
        self.detail_raw = false;
        self.detail_scroll = 0;
    }

    fn set_inspection<T: serde::Serialize>(
        &mut self,
        title: String,
        lines: Vec<String>,
        value: &T,
    ) {
        self.detail = Some((format!(" {title} · F2 JSON · Esc closes "), lines));
        self.detail_json = Some(
            serde_json::to_string_pretty(value)
                .unwrap_or_else(|error| format!("Unable to format detail: {error}"))
                .lines()
                .map(str::to_string)
                .collect(),
        );
        self.detail_raw = false;
        self.detail_scroll = 0;
    }

    fn inspect_component(&mut self) {
        let local = self
            .local_snapshot
            .as_ref()
            .map_or(&[][..], |snapshot| snapshot.components.as_slice());
        if let Some(component) = local.get(self.selected).cloned() {
            let lines = vec![
                format!("Name: {}", component.id),
                format!("Kind: {}", component.kind),
                format!("State: {}", component.status),
                format!(
                    "Uptime: {} seconds",
                    component.uptime_seconds.unwrap_or_default()
                ),
                format!("Restarts: {}", component.restarts),
                format!(
                    "Last error: {}",
                    component.last_error.as_deref().unwrap_or("none")
                ),
            ];
            self.set_inspection(
                format!("Local component {}", component.id),
                lines,
                &component,
            );
            return;
        }
        let group_index = self.selected.saturating_sub(local.len());
        let groups = self.filtered_groups();
        if let Some(group) = groups.get(group_index).copied().cloned() {
            let lines = vec![
                format!("Group: {}", group.name),
                format!("Kind: {}", group.kind.as_str()),
                format!("Backend: {}", group.backend.as_str()),
                format!(
                    "Available / desired: {} / {}",
                    group.available, group.desired
                ),
                format!("Minimum desired: {}", group.min_desired),
                format!(
                    "Scaling: {}",
                    if group.manageable {
                        "available"
                    } else {
                        "read-only"
                    }
                ),
            ];
            self.set_inspection(format!("Group {}", group.name), lines, &group);
            return;
        }
        let replica_index = group_index.saturating_sub(groups.len());
        let Some(replica) = self
            .replicas
            .as_ref()
            .and_then(|replicas| replicas.replicas.get(replica_index))
            .cloned()
        else {
            return;
        };
        let running = self
            .replicas
            .as_ref()
            .and_then(|replicas| replicas.running_tasks.get(&replica.replica_id))
            .copied()
            .unwrap_or_default();
        let lines = vec![
            format!(
                "Replica: {}",
                replica
                    .display_name
                    .as_deref()
                    .unwrap_or(&replica.instance_id)
            ),
            format!("ID: {}", replica.replica_id),
            format!(
                "Kind: {} · status: {:?}",
                replica.replica_type.as_str(),
                replica.status
            ),
            format!("Host: {}", replica.host.as_deref().unwrap_or("unknown")),
            format!(
                "Version: {}",
                replica.version.as_deref().unwrap_or("unknown")
            ),
            format!("Running tasks: {running}"),
            format!("Last heartbeat: {}", replica.last_heartbeat_at),
            format!("Last seen: {}", replica.last_seen_at),
        ];
        self.set_inspection(format!("Replica {}", replica.instance_id), lines, &replica);
    }

    async fn inspect_workflow(&mut self) {
        let Some(workflow) = self
            .filtered_workflows()
            .get(self.selected)
            .copied()
            .cloned()
        else {
            return;
        };
        let workflow = if let Some(id) = workflow.id {
            self.client.fetch_workflow(id).await.unwrap_or(workflow)
        } else {
            workflow
        };
        let mut lines = vec![
            format!("Workflow: {}", workflow.name),
            format!(
                "ID: {}",
                workflow
                    .id
                    .map_or_else(|| "not persisted".into(), |id| id.to_string())
            ),
            format!("Key: {}", workflow.key.as_deref().unwrap_or("unknown")),
            format!(
                "Namespace: {}",
                workflow.namespace.as_deref().unwrap_or("none")
            ),
            format!(
                "Version: {} · {}",
                workflow.version,
                if workflow.enabled {
                    "enabled"
                } else {
                    "disabled"
                }
            ),
            format!(
                "Created: {}",
                workflow
                    .created_at
                    .map_or_else(|| "unknown".into(), |time| time.to_string())
            ),
            format!(
                "Updated: {}",
                workflow
                    .updated_at
                    .map_or_else(|| "unknown".into(), |time| time.to_string())
            ),
            "Use F2 for the full graph and input/output contract.".into(),
        ];
        if let Some(id) = workflow.id
            && let Ok(triggers) = self.client.fetch_workflow_triggers(id).await
        {
            lines.push("Triggers:".into());
            lines.extend(triggers.into_iter().map(|trigger| {
                format!(
                    "  {} · {} · {}",
                    trigger.kind.as_str(),
                    if trigger.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    },
                    trigger
                        .id
                        .map_or_else(|| "unsaved".into(), |id| id.to_string()),
                )
            }));
        }
        self.set_inspection(format!("Workflow {}", workflow.name), lines, &workflow);
    }

    async fn inspect_pipeline(&mut self) {
        let Some(pipeline) = self
            .filtered_pipelines()
            .get(self.selected)
            .copied()
            .cloned()
        else {
            return;
        };
        let pipeline = match pipeline.id {
            Some(id) => self.client.fetch_pipeline(id).await.unwrap_or(pipeline),
            None => pipeline,
        };
        let mut lines = vec![
            format!("Pipeline: {}", pipeline.name),
            format!(
                "ID: {}",
                pipeline
                    .id
                    .map_or_else(|| "not persisted".into(), |id| id.to_string())
            ),
            format!(
                "Key: {} · namespace: {}",
                pipeline.key.as_deref().unwrap_or("none"),
                pipeline.namespace.as_deref().unwrap_or("none")
            ),
            format!(
                "State: {} · kind: {}",
                if pipeline.enabled {
                    "enabled"
                } else {
                    "disabled"
                },
                if Self::is_mission_recipe(&pipeline) {
                    "mission recipe"
                } else {
                    "ordinary"
                }
            ),
            format!(
                "Members: {} · links: {} · joins: {}",
                pipeline.graph.members.len(),
                pipeline.graph.links.len(),
                pipeline.graph.joins.len()
            ),
            format!(
                "Description: {}",
                pipeline.description.as_deref().unwrap_or("none")
            ),
            "Members:".into(),
        ];
        lines.extend(
            pipeline
                .graph
                .members
                .iter()
                .map(|member| format!("  {} → workflow {}", member.key, member.workflow_id)),
        );
        lines.push("Links:".into());
        lines.extend(pipeline.graph.links.iter().map(|link| {
            format!(
                "  {} -{}→ {}{}",
                link.from,
                link.on.as_str(),
                link.to,
                if link.enabled { "" } else { " (disabled)" }
            )
        }));
        if let Some(id) = pipeline.id
            && let Ok(value) = self.client.fetch_pipeline_triggers(id).await
            && let Ok(triggers) = serde_json::from_value::<Vec<PipelineTrigger>>(value.into())
        {
            lines.push("Triggers:".into());
            lines.extend(triggers.into_iter().map(|trigger| {
                format!(
                    "  {} · {} · {}",
                    trigger.kind.as_str(),
                    if trigger.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    },
                    trigger
                        .id
                        .map_or_else(|| "unsaved".into(), |id| id.to_string()),
                )
            }));
        }
        self.set_inspection(format!("Pipeline {}", pipeline.name), lines, &pipeline);
    }

    fn inspect_approval(&mut self) {
        let Some(approval) = self
            .filtered_approvals()
            .get(self.selected)
            .copied()
            .cloned()
        else {
            return;
        };
        let lines = vec![
            format!(
                "Effect: {}",
                approval
                    .get("effect_id")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
            ),
            format!(
                "Request: {}",
                approval
                    .get("prompt")
                    .or_else(|| approval.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("approval requested")
            ),
            "Use a to approve or r to reject after closing this view.".into(),
        ];
        self.set_inspection("Approval".into(), lines, &approval);
    }

    pub(super) fn filtered_workflows(&self) -> Vec<&WorkflowDefinition> {
        self.workflows
            .iter()
            .filter(|item| matches_query(&item.name, &self.query))
            .collect()
    }

    pub(super) fn filtered_pipelines(&self) -> Vec<&Pipeline> {
        self.pipelines
            .iter()
            .filter(|item| {
                matches_query(
                    &format!("{} {}", item.name, item.key.as_deref().unwrap_or_default()),
                    &self.query,
                )
            })
            .collect()
    }

    pub(super) fn filtered_pipeline_runs(&self) -> Vec<&PipelineRun> {
        let source = if self.pipeline_history {
            self.pipeline_page
                .as_ref()
                .map(|page| page.items.as_slice())
                .unwrap_or(&self.pipeline_runs)
        } else {
            &self.pipeline_runs
        };
        source
            .iter()
            .filter(|item| {
                (self.pipeline_history || !item.status.is_terminal())
                    && matches_query(
                        &format!("{} {} {}", item.id, item.pipeline_id, item.status.as_str()),
                        &self.query,
                    )
            })
            .collect()
    }

    pub(super) fn filtered_runs(&self) -> Vec<&WorkflowRun> {
        let source = if self.workflow_history {
            self.workflow_page
                .as_ref()
                .map(|page| page.items.as_slice())
                .unwrap_or(&self.runs)
        } else {
            &self.runs
        };
        source
            .iter()
            .filter(|item| {
                (self.workflow_history || !item.status.is_terminal())
                    && matches_query(
                        &format!(
                            "{} {} {}",
                            item.id,
                            item.status.as_str(),
                            item.name.as_deref().unwrap_or_default()
                        ),
                        &self.query,
                    )
            })
            .collect()
    }

    pub(super) fn filtered_missions(&self) -> Vec<&OrchestrationBinding> {
        self.missions
            .iter()
            .filter(|item| {
                matches_query(
                    &format!(
                        "{} {} {} {}",
                        item.id,
                        item.scope,
                        item.correlation_key,
                        item.status.as_str()
                    ),
                    &self.query,
                )
            })
            .collect()
    }

    pub(super) fn filtered_approvals(&self) -> Vec<&Value> {
        self.approvals
            .iter()
            .filter(|item| matches_query(&item.to_string(), &self.query))
            .collect()
    }

    pub(super) fn filtered_groups(&self) -> Vec<&ProvisionedGroup> {
        self.groups
            .iter()
            .filter(|item| {
                matches_query(
                    &format!("{} {}", item.name, item.kind.as_str()),
                    &self.query,
                )
            })
            .collect()
    }

    pub(super) fn item_count(&self) -> usize {
        match self.tab {
            Tab::Components => {
                self.local_snapshot
                    .as_ref()
                    .map_or(0, |value| value.components.len())
                    + self.filtered_groups().len()
                    + self
                        .replicas
                        .as_ref()
                        .map_or(0, |value| value.replicas.len())
            }
            Tab::Workflows => self.filtered_workflows().len(),
            Tab::Pipelines => self.filtered_pipelines().len(),
            Tab::WorkflowRuns => self.filtered_runs().len(),
            Tab::PipelineRuns => self.filtered_pipeline_runs().len(),
            Tab::Missions => self.filtered_missions().len(),
            Tab::Attention => self.filtered_approvals().len(),
            Tab::Schedules => self.schedule_entries().len(),
            Tab::Ingress => self.adapters.len(),
            Tab::Diagnostics => self.diagnostic_lines().len(),
            Tab::Logs => self.logs.len().max(1),
            Tab::System => self.system_lines().len(),
            _ => 1,
        }
    }

    pub(super) fn clamp_selection(&mut self) {
        self.selected = self.selected.min(self.item_count().saturating_sub(1));
    }

    pub(super) fn draw(&self, frame: &mut ratatui::Frame) {
        let [header, body, status, footer] = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(4),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        let tabs = if header.width < 72 {
            vec![Span::styled(
                format!(
                    " ← {}/{} {} → ",
                    self.tab.index() + 1,
                    Tab::ALL.len(),
                    self.tab.name()
                ),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )]
        } else {
            let tab_start = self
                .tab
                .index()
                .saturating_sub(1)
                .min(Tab::ALL.len().saturating_sub(3));
            Tab::ALL
                .iter()
                .enumerate()
                .skip(tab_start)
                .take(3)
                .flat_map(|(index, tab)| {
                    let style = if *tab == self.tab {
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    [
                        Span::styled(format!(" {}:{} ", index + 1, tab.name()), style),
                        Span::raw(" "),
                    ]
                })
                .collect::<Vec<_>>()
        };
        let freshness = if let Some(progress) = &self.progress {
            if progress.stale || progress.updated_at.elapsed() > Duration::from_secs(6) {
                "stale"
            } else {
                "connected"
            }
        } else {
            self.refreshed_at.map_or("connecting", |at| {
                if at.elapsed() > Duration::from_secs(6) {
                    "stale"
                } else {
                    "connected"
                }
            })
        };
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(tabs),
                Line::raw(format!(
                    "{} · {} · {}",
                    self.server,
                    self.organization_label(),
                    freshness
                )),
            ])
            .block(Block::default().borders(Borders::ALL).title(format!(
                " {} ",
                crate::identity::title(
                    self.system_profile.as_ref().map(|profile| profile.profile),
                    "Operations"
                )
            ))),
            header,
        );
        self.draw_body(frame, body);
        frame.render_widget(
            Paragraph::new(self.status.clone())
                .block(Block::default().borders(Borders::ALL).title(" Status ")),
            status,
        );
        let prompt = match &self.input {
            Some(InputMode::Search(value)) => format!("search: {value}_  · Enter apply · Esc cancel"),
            Some(InputMode::Command(value)) => format!("command: {value}_ · Enter select · Esc cancel"),
            Some(InputMode::ScheduleTarget(value)) => format!("schedule owner (workflow or pipeline name/ID): {value}_ · Enter next"),
            Some(InputMode::ScheduleCron { buffer, .. }) => format!("cron expression: {buffer}_ · Enter save · Esc cancel"),
            Some(InputMode::RunFilter { buffer, .. }) => format!("filter (status=failed from=YYYY-MM-DD to=YYYY-MM-DD): {buffer}_"),
            Some(InputMode::LaunchJson(value)) => format!("advanced workflow input JSON: {value}_  · Enter launch · Esc cancel"),
            Some(InputMode::PipelineLaunchJson(value)) => format!("advanced pipeline input JSON: {value}_  · Enter launch · Esc cancel"),
            Some(InputMode::LaunchForm(form)) => format!("{}  · Enter next · Esc cancel", form.prompt()),
            Some(InputMode::PipelineLaunchForm(form)) => format!("{}  · Enter next · Esc cancel", form.prompt()),
            Some(InputMode::MissionRecipe(value)) => format!("mission recipe name or key: {value}_ · Enter select · Esc cancel"),
            Some(InputMode::MissionLaunchForm(form)) => format!("{} · Enter next · Esc cancel", form.prompt()),
            Some(InputMode::ReplayStep { buffer, .. }) => format!("replay from step id: {buffer}_ · Enter review · Esc cancel"),
            Some(InputMode::MissionSteer { buffer, .. }) => format!("steer mission: {buffer}_ · Enter send · Esc cancel"),
            Some(InputMode::Confirm(confirm)) => confirm.prompt(),
            None if let Some(progress) = &self.progress => {
                if let Some(path) = &progress.download_path { format!("artifact destination: {path}_ · Enter save · Esc cancel") }
                else if progress.pending_overwrite.is_some() { "overwrite existing destination? y/N".into() }
                else if progress.inspection.is_some() { "1-9 choose artifact · d download · j/k scroll · Esc graph".into() }
                else { "Enter investigate/member · g graph · t Gantt · s summary · F2 JSON · Esc list".into() }
            },
            None if self.tab == Tab::Workflows => "n guided launch · F2 advanced input · e enable/disable · Enter inspect · Tab views · ? help".into(),
            None if self.tab == Tab::Pipelines => "n guided launch/mission ingress · F2 advanced input · e enable/disable · Enter inspect · Tab views".into(),
            None if self.tab == Tab::WorkflowRuns => "h history · f filter · n/b pages · o sort · Enter progress · p/u/x controls · y/e replay".into(),
            None if self.tab == Tab::PipelineRuns => "h history · f filter · n/b pages · o sort · Enter progress · p/u/x controls".into(),
            None if self.tab == Tab::Missions => "n start recipe · j/k select · Enter inspect · s steer · x cancel · / search · r refresh · q quit".into(),
            None if self.tab == Tab::Attention => "j/k select · a approve · r reject · / search · q quit".into(),
            None if self.tab == Tab::Schedules => "n new cron · e edit · Space enable/disable · Enter history · : commands".into(),
            None if self.tab == Tab::Ingress => "Enter deliveries · j/k select · r refresh · : commands".into(),
            None if self.tab == Tab::Diagnostics => "Enter source · j/k select · r refresh · : commands".into(),
            None if self.tab == Tab::Logs => "j/k scroll · / text search · 1 all · 2 error · 3 warn · 4 info · 5 debug · Space pause · f follow · q quit".into(),
            None => "Tab/←/→ views · j/k select · Enter inspect · ? help · / search · r refresh · q quit".into(),
        };
        frame.render_widget(
            Paragraph::new(prompt).style(Style::default().fg(Color::DarkGray)),
            footer,
        );
    }

    pub(super) fn draw_body(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        if let Some(InputMode::Command(query)) = &self.input {
            let mut choices = Tab::ALL
                .iter()
                .map(|tab| tab.name().to_string())
                .collect::<Vec<_>>();
            choices.extend(["Refresh".into(), "Help".into()]);
            let choices = choices
                .into_iter()
                .filter(|choice| matches_query(choice, query))
                .take(usize::from(area.height.saturating_sub(2)))
                .map(ListItem::new)
                .collect::<Vec<_>>();
            frame.render_widget(
                List::new(choices)
                    .block(Block::default().borders(Borders::ALL).title(" Commands ")),
                area,
            );
            return;
        }
        if let Some(progress) = &self.progress {
            progress.draw(frame, area);
            return;
        }
        if let Some((title, lines)) = &self.detail {
            if self.schedule_detail.is_some() && !self.detail_raw {
                let visible = usize::from(area.height.saturating_sub(2)).max(1);
                let selected = self.detail_scroll as usize;
                let start = selected.saturating_sub(visible.saturating_sub(1));
                let rows = self
                    .schedule_firings
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(visible)
                    .map(|(index, firing)| {
                        ListItem::new(Self::firing_line(firing)).style(if index == selected {
                            Style::default().bg(Color::DarkGray)
                        } else {
                            Style::default()
                        })
                    })
                    .collect::<Vec<_>>();
                let rows = if rows.is_empty() {
                    vec![ListItem::new("No recorded firings")]
                } else {
                    rows
                };
                frame.render_widget(
                    List::new(rows).block(
                        Block::default().borders(Borders::ALL).title(
                            " Schedule history · j/k select · o open run · n older · F2 JSON ",
                        ),
                    ),
                    area,
                );
                return;
            }
            let lines = if self.detail_raw {
                self.detail_json.as_ref().unwrap_or(lines)
            } else {
                lines
            };
            frame.render_widget(
                Paragraph::new(lines.join("\n"))
                    .scroll((self.detail_scroll, 0))
                    .block(Block::default().borders(Borders::ALL).title(title.as_str())),
                area,
            );
            return;
        }
        if self.active_adapter.is_some() {
            let lines = self
                .adapter_deliveries
                .iter()
                .map(|delivery| {
                    Line::raw(format!(
                        "{}  {:<16}  {}",
                        delivery.id,
                        delivery.state,
                        delivery.error.as_deref().unwrap_or(""),
                    ))
                })
                .collect::<Vec<_>>();
            let visible = usize::from(area.height.saturating_sub(2)).max(1);
            let start = self.selected.saturating_sub(visible.saturating_sub(1));
            frame.render_widget(
                List::new(
                    lines
                        .into_iter()
                        .enumerate()
                        .skip(start)
                        .take(visible)
                        .map(|(index, line)| {
                            ListItem::new(line).style(if index == self.selected {
                                Style::default().bg(Color::DarkGray)
                            } else {
                                Style::default()
                            })
                        })
                        .collect::<Vec<_>>(),
                )
                .block(Block::default().borders(Borders::ALL).title(format!(
                    " Deliveries · {} poll attempts · o attempts · p status · a/t/d decision ",
                    self.adapter_attempts.len()
                ))),
                area,
            );
            return;
        }
        let lines = match self.tab {
            Tab::Overview => self.overview_lines(),
            Tab::Components => self.component_lines(),
            Tab::Workflows => self.workflow_lines(),
            Tab::Pipelines => self.pipeline_lines(),
            Tab::WorkflowRuns => self.run_lines(),
            Tab::PipelineRuns => self.pipeline_run_lines(),
            Tab::Missions => self.mission_lines(),
            Tab::Attention => self.approval_lines(),
            Tab::Schedules => self.schedule_lines(),
            Tab::Ingress => self.ingress_lines(),
            Tab::Diagnostics => self.diagnostic_lines(),
            Tab::Logs => self.log_lines(),
            Tab::System => self.system_lines(),
        };
        let visible = usize::from(area.height.saturating_sub(2)).max(1);
        let start = self.selected.saturating_sub(visible.saturating_sub(1));
        let items = lines
            .into_iter()
            .enumerate()
            .skip(start)
            .take(visible)
            .map(|(index, line)| {
                let style = if index == self.selected && self.tab != Tab::Overview {
                    Style::default().bg(Color::DarkGray)
                } else {
                    Style::default()
                };
                ListItem::new(line).style(style)
            })
            .collect::<Vec<_>>();
        frame.render_widget(
            List::new(items).block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(match self.tab {
                        Tab::WorkflowRuns => format!(
                            " Workflow Runs · {} ",
                            if self.workflow_history {
                                "history"
                            } else {
                                "non-terminal"
                            }
                        ),
                        Tab::PipelineRuns => format!(
                            " Pipeline Runs · {} ",
                            if self.pipeline_history {
                                "history"
                            } else {
                                "non-terminal"
                            }
                        ),
                        _ => format!(
                            " {} · {}/{} ",
                            self.tab.name(),
                            self.selected.saturating_add(1).min(self.item_count()),
                            self.item_count()
                        ),
                    }),
            ),
            area,
        );
    }

    pub(super) fn overview_lines(&self) -> Vec<Line<'static>> {
        let active = self
            .runs
            .iter()
            .filter(|run| run.status.is_active())
            .count();
        let failed = self
            .runs
            .iter()
            .filter(|run| run.status.as_str() == "failed")
            .count();
        let replicas = self
            .replicas
            .as_ref()
            .map_or(0, |value| value.replicas.len());
        let stale = self.replicas.as_ref().map_or(0, |value| {
            value
                .replicas
                .iter()
                .filter(|replica| replica.status != ReplicaStatus::Live)
                .count()
        });
        vec![
            format!("workflows: {}", self.workflows.len()),
            format!(
                "runs: {} active · {} failed · {} total",
                active,
                failed,
                self.runs.len()
            ),
            format!(
                "components: {} groups · {} replicas · {} stale/offline",
                self.groups.len(),
                replicas,
                stale
            ),
            format!(
                "local host: {}",
                self.local_snapshot
                    .as_ref()
                    .map(|snapshot| format!(
                        "{} · {} components · {}",
                        snapshot.host_id,
                        snapshot.components.len(),
                        snapshot.updated_at
                    ))
                    .unwrap_or_else(|| "not attached".into())
            ),
            self.profile_summary(),
            format!(
                "filter: {}",
                if self.query.is_empty() {
                    "none"
                } else {
                    &self.query
                }
            ),
        ]
        .into_iter()
        .map(Line::raw)
        .collect()
    }

    pub(super) fn system_lines(&self) -> Vec<Line<'static>> {
        let mut lines = vec![format!("Server: {}", self.server)];
        if let Some(profile) = &self.system_profile {
            lines.extend([
                format!("Edition: {}", profile.profile),
                format!("Topology: {:?}", profile.topology),
                format!(
                    "Access: {:?} · network: {:?}",
                    profile.access_mode, profile.network_exposure
                ),
                format!("License: {:?}", profile.license_state),
                format!(
                    "Admissions: {}",
                    if profile.admissions_paused {
                        "paused"
                    } else {
                        "open"
                    }
                ),
            ]);
            if let Some(expires) = profile.license_expires_at {
                lines.push(format!("License expires: {expires}"));
            }
            if let Some(grace) = profile.license_grace_ends_at {
                lines.push(format!("License grace ends: {grace}"));
            }
            if let Some(transition) = &profile.transition {
                lines.push(format!(
                    "Transition: {} → {} · {:?} · {} blockers",
                    transition.source,
                    transition.target,
                    transition.state,
                    transition.blocker_count
                ));
                if let Some(message) = &transition.message {
                    lines.push(format!("Transition detail: {message}"));
                }
            }
            lines.push(format!(
                "Capabilities: {}",
                profile
                    .capabilities
                    .iter()
                    .map(|capability| capability.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            lines.extend(profile.capability_availability.iter().map(|item| {
                format!(
                    "  {}: {:?}{}",
                    item.capability.as_str(),
                    item.state,
                    item.reason
                        .as_ref()
                        .map(|reason| format!(" · {reason}"))
                        .unwrap_or_default()
                )
            }));
        } else {
            lines.push("Edition: Unknown · system profile unavailable".into());
        }
        if let Some(local) = &self.local_snapshot {
            lines.extend([
                String::new(),
                format!(
                    "Local host: {} · {:?} · PID {}",
                    local.host_id, local.host_kind, local.pid
                ),
                format!(
                    "Started: {} · updated: {}",
                    local.started_at, local.updated_at
                ),
                format!(
                    "Components: {} · log: {}",
                    local.components.len(),
                    local.log_location
                ),
            ]);
        }
        lines.into_iter().map(Line::raw).collect()
    }

    fn profile_summary(&self) -> String {
        let Some(profile) = &self.system_profile else {
            return "mode: unavailable".into();
        };
        let mode = match profile.profile {
            runinator_models::operating_profile::OperatingProfile::Personal => "local",
            runinator_models::operating_profile::OperatingProfile::Team => "shared",
            runinator_models::operating_profile::OperatingProfile::Distributed => "distributed",
        };
        let license = match profile.license_state {
            runinator_models::licensing::LicenseState::NotRequired => "license not required",
            runinator_models::licensing::LicenseState::Valid => "license valid",
            runinator_models::licensing::LicenseState::Grace => "license grace period",
            runinator_models::licensing::LicenseState::Restricted => "license restricted",
            runinator_models::licensing::LicenseState::Missing => "license missing",
            runinator_models::licensing::LicenseState::Invalid => "license invalid",
        };
        let progress =
            profile
                .transition
                .as_ref()
                .map_or("", |transition| {
                    match transition.state {
                runinator_models::operating_profile::ProfileTransitionState::Draining => {
                    " · finishing current work"
                }
                runinator_models::operating_profile::ProfileTransitionState::ReconfiguringEdge => {
                    " · securing local access"
                }
                _ => "",
            }
                });
        format!("mode: {mode} · {license}{progress}")
    }

    pub(super) fn organization_label(&self) -> String {
        let mut orgs = self.workflows.iter().filter_map(|workflow| workflow.org_id);
        let Some(first) = orgs.next() else {
            return "platform scope".into();
        };
        if orgs.all(|id| id == first) {
            format!("org {first}")
        } else {
            "multiple organizations".into()
        }
    }

    pub(super) fn component_lines(&self) -> Vec<Line<'static>> {
        let mut lines = self
            .local_snapshot
            .as_ref()
            .into_iter()
            .flat_map(|snapshot| {
                snapshot.components.iter().map(|component| {
                    format!(
                        "local {:<22} {:<12} {:<10} up={}s restarts={}{}",
                        component.id,
                        component.kind,
                        component.status,
                        component.uptime_seconds.unwrap_or_default(),
                        component.restarts,
                        component
                            .last_error
                            .as_ref()
                            .map(|error| format!(" error={error}"))
                            .unwrap_or_default(),
                    )
                })
            })
            .collect::<Vec<_>>();
        lines.extend(self.filtered_groups().into_iter().map(|group| {
            format!(
                "group {:<22} {:<12} {}/{}{}",
                group.name,
                group.kind.as_str(),
                group.available,
                group.desired,
                if group.manageable {
                    "  +/-"
                } else {
                    "  read-only"
                }
            )
        }));
        if let Some(replicas) = &self.replicas {
            lines.extend(replicas.replicas.iter().map(|replica| {
                format!(
                    "replica {:<20} {:<12} {:?}  {}",
                    replica
                        .display_name
                        .as_deref()
                        .unwrap_or(&replica.instance_id),
                    replica.replica_type.as_str(),
                    replica.status,
                    replica.last_heartbeat_at
                )
            }));
        }
        lines.into_iter().map(Line::raw).collect()
    }

    pub(super) fn workflow_lines(&self) -> Vec<Line<'static>> {
        self.filtered_workflows()
            .into_iter()
            .map(|workflow| {
                format!(
                    "{:<42} v{}  {}",
                    workflow.name,
                    workflow.version,
                    if workflow.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                )
            })
            .map(Line::raw)
            .collect()
    }

    pub(super) fn run_lines(&self) -> Vec<Line<'static>> {
        self.filtered_runs()
            .into_iter()
            .map(|run| {
                format!(
                    "{}  {:<18} {:<28} {}",
                    run.id,
                    run.status.as_str(),
                    run.name.as_deref().unwrap_or(""),
                    run.message.as_deref().unwrap_or("")
                )
            })
            .map(Line::raw)
            .collect()
    }

    pub(super) fn pipeline_lines(&self) -> Vec<Line<'static>> {
        self.filtered_pipelines()
            .into_iter()
            .map(|pipeline| {
                let kind = if Self::is_mission_recipe(pipeline) {
                    "mission recipe"
                } else {
                    "ordinary"
                };
                Line::raw(format!(
                    "{:<42}  {:<14}  {:<8}  {} members",
                    pipeline.name,
                    kind,
                    if pipeline.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    },
                    pipeline.graph.members.len()
                ))
            })
            .collect()
    }

    pub(super) fn pipeline_run_lines(&self) -> Vec<Line<'static>> {
        self.filtered_pipeline_runs()
            .into_iter()
            .map(|run| {
                Line::raw(format!(
                    "{}  {:<14}  pipeline {}{}",
                    run.id,
                    run.status.as_str(),
                    run.pipeline_id,
                    run.orchestration_binding_id
                        .map(|id| format!("  mission {id}"))
                        .unwrap_or_default()
                ))
            })
            .collect()
    }

    pub(super) fn mission_lines(&self) -> Vec<Line<'static>> {
        if self.missions.is_empty() {
            return vec![Line::raw(
                "No missions are installed or active. Install a mission recipe from Command Center or the CLI.",
            )];
        }
        self.filtered_missions()
            .into_iter()
            .map(|mission| {
                format!(
                    "{}  {:<12} {:<18} epoch {:<3} {}",
                    mission.id,
                    mission.status.as_str(),
                    mission.current_phase.as_deref().unwrap_or("between phases"),
                    mission.current_epoch,
                    mission.correlation_key,
                )
            })
            .map(Line::raw)
            .collect()
    }

    pub(super) fn approval_lines(&self) -> Vec<Line<'static>> {
        if self.approvals.is_empty() {
            return vec![Line::raw("No missions or workflows require attention.")];
        }
        self.filtered_approvals()
            .into_iter()
            .map(|approval| {
                let id = approval
                    .get("effect_id")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown effect");
                let prompt = approval
                    .get("prompt")
                    .or_else(|| approval.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("approval requested");
                format!("{id}  {prompt}")
            })
            .map(Line::raw)
            .collect()
    }

    fn schedule_entries(&self) -> Vec<ScheduleEntry> {
        self.workflow_triggers
            .iter()
            .cloned()
            .map(ScheduleEntry::Workflow)
            .chain(
                self.pipeline_triggers
                    .iter()
                    .cloned()
                    .map(ScheduleEntry::Pipeline),
            )
            .filter(|entry| {
                let name = match entry {
                    ScheduleEntry::Workflow(trigger) => self
                        .workflows
                        .iter()
                        .find(|workflow| workflow.id == Some(trigger.workflow_id))
                        .map_or("workflow", |workflow| workflow.name.as_str()),
                    ScheduleEntry::Pipeline(trigger) => self
                        .pipelines
                        .iter()
                        .find(|pipeline| pipeline.id == Some(trigger.pipeline_id))
                        .map_or("pipeline", |pipeline| pipeline.name.as_str()),
                };
                matches_query(&format!("{} {}", name, entry.owner_id()), &self.query)
            })
            .collect()
    }

    fn schedule_lines(&self) -> Vec<Line<'static>> {
        let entries = self.schedule_entries();
        if entries.is_empty() {
            return vec![Line::raw("No matching cron triggers.")];
        }
        entries
            .into_iter()
            .map(|entry| {
                let (kind, name) = match &entry {
                    ScheduleEntry::Workflow(trigger) => (
                        "workflow",
                        self.workflows
                            .iter()
                            .find(|workflow| workflow.id == Some(trigger.workflow_id))
                            .map_or("unknown", |workflow| workflow.name.as_str()),
                    ),
                    ScheduleEntry::Pipeline(trigger) => (
                        "pipeline",
                        self.pipelines
                            .iter()
                            .find(|pipeline| pipeline.id == Some(trigger.pipeline_id))
                            .map_or("unknown", |pipeline| pipeline.name.as_str()),
                    ),
                };
                let next = entry
                    .next_execution()
                    .map_or_else(|| "unanchored".into(), |at| at.to_rfc3339());
                let state = if !entry.enabled() {
                    "disabled"
                } else if entry
                    .next_execution()
                    .is_some_and(|at| at < chrono::Utc::now())
                {
                    "overdue"
                } else {
                    "scheduled"
                };
                Line::raw(format!("{kind:<8} {name:<28} {state:<10} next {next}"))
            })
            .collect()
    }

    fn ingress_lines(&self) -> Vec<Line<'static>> {
        if self.adapters.is_empty() {
            return vec![Line::raw("No ingress adapters available.")];
        }
        self.adapters
            .iter()
            .map(|adapter| {
                let summary =
                    self.adapter_health
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|summary| {
                            summary
                                .get("adapter")
                                .and_then(|value| value.get("id"))
                                .and_then(Value::as_str)
                                .is_some_and(|id| id == adapter.id.to_string())
                        });
                let state = summary
                    .and_then(|summary| summary.get("state"))
                    .and_then(Value::as_str)
                    .unwrap_or(if adapter.enabled {
                        "unknown"
                    } else {
                        "disabled"
                    });
                let last = summary
                    .and_then(|summary| summary.get("last_attempt_at"))
                    .and_then(Value::as_str)
                    .unwrap_or("never");
                Line::raw(format!(
                    "{:<24} {:<13} {:<11} last poll {} · {}",
                    adapter.name, adapter.kind, state, last, adapter.id
                ))
            })
            .collect()
    }

    fn diagnostic_lines(&self) -> Vec<Line<'static>> {
        let mut lines = vec![Line::raw(format!("Connection: {}", self.status))];
        if self
            .refreshed_at
            .is_none_or(|at| at.elapsed() > Duration::from_secs(6))
        {
            lines.push(Line::raw("Connection data is stale · r refresh"));
        }
        for group in self
            .groups
            .iter()
            .filter(|group| group.available < group.desired)
            .take(10)
        {
            lines.push(Line::raw(format!(
                "Component group {} · {}/{} available",
                group.name, group.available, group.desired
            )));
        }
        for run in self
            .runs
            .iter()
            .filter(|run| run.status.as_str() == "failed")
            .take(10)
        {
            lines.push(Line::raw(format!(
                "Failed workflow run {} · {}",
                run.id,
                run.message.as_deref().unwrap_or("no message")
            )));
        }
        for run in self
            .pipeline_runs
            .iter()
            .filter(|run| run.status.as_str() == "failed")
            .take(10)
        {
            lines.push(Line::raw(format!(
                "Failed pipeline run {} · {}",
                run.id,
                run.message.as_deref().unwrap_or("no message")
            )));
        }
        for summary in self
            .adapter_health
            .as_array()
            .into_iter()
            .flatten()
            .filter(|summary| {
                summary
                    .get("state")
                    .and_then(Value::as_str)
                    .is_some_and(|state| matches!(state, "failing" | "unavailable"))
            })
            .take(10)
        {
            let name = summary
                .get("adapter")
                .and_then(|adapter| adapter.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("adapter");
            let state = summary
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let error = summary
                .get("latest_error")
                .and_then(Value::as_str)
                .unwrap_or("");
            lines.push(Line::raw(format!("Adapter {name} · {state} · {error}")));
        }
        for (id, count) in self.skipped_schedules.iter().take(10) {
            lines.push(Line::raw(format!(
                "Skipped schedule {id} · {count} recent slot(s)"
            )));
        }
        for entry in self
            .schedule_entries()
            .into_iter()
            .filter(|entry| {
                entry.enabled()
                    && entry
                        .next_execution()
                        .is_some_and(|at| at < chrono::Utc::now())
            })
            .take(10)
        {
            lines.push(Line::raw(format!(
                "Overdue schedule · {}",
                entry.owner_id()
            )));
        }
        lines
    }

    fn jump_diagnostic(&mut self) {
        let mut index = self.selected;
        if index == 0 {
            self.switch_tab(Tab::System);
            return;
        }
        index -= 1;
        if self
            .refreshed_at
            .is_none_or(|at| at.elapsed() > Duration::from_secs(6))
        {
            if index == 0 {
                self.switch_tab(Tab::System);
                return;
            }
            index -= 1;
        }
        let unhealthy_groups = self
            .groups
            .iter()
            .filter(|group| group.available < group.desired)
            .take(10)
            .collect::<Vec<_>>();
        if index < unhealthy_groups.len() {
            let name = unhealthy_groups[index].name.clone();
            self.switch_tab(Tab::Components);
            self.selected = self
                .filtered_groups()
                .iter()
                .position(|group| group.name == name)
                .map_or(0, |position| {
                    position
                        + self
                            .local_snapshot
                            .as_ref()
                            .map_or(0, |snapshot| snapshot.components.len())
                });
            return;
        }
        index -= unhealthy_groups.len();
        let failed_runs = self
            .runs
            .iter()
            .filter(|run| run.status.as_str() == "failed")
            .take(10)
            .map(|run| run.id)
            .collect::<Vec<_>>();
        if index < failed_runs.len() {
            let id = failed_runs[index];
            self.workflow_history = true;
            self.switch_tab(Tab::WorkflowRuns);
            self.selected = self
                .filtered_runs()
                .iter()
                .position(|run| run.id == id)
                .unwrap_or(0);
            return;
        }
        index -= failed_runs.len();
        let failed_pipelines = self
            .pipeline_runs
            .iter()
            .filter(|run| run.status.as_str() == "failed")
            .take(10)
            .map(|run| run.id)
            .collect::<Vec<_>>();
        if index < failed_pipelines.len() {
            let id = failed_pipelines[index];
            self.pipeline_history = true;
            self.switch_tab(Tab::PipelineRuns);
            self.selected = self
                .filtered_pipeline_runs()
                .iter()
                .position(|run| run.id == id)
                .unwrap_or(0);
            return;
        }
        index -= failed_pipelines.len();
        let failing_adapters = self
            .adapter_health
            .as_array()
            .into_iter()
            .flatten()
            .filter(|summary| {
                summary
                    .get("state")
                    .and_then(Value::as_str)
                    .is_some_and(|state| matches!(state, "failing" | "unavailable"))
            })
            .take(10)
            .filter_map(|summary| {
                summary
                    .get("adapter")
                    .and_then(|adapter| adapter.get("id"))
                    .and_then(Value::as_str)
                    .and_then(|id| uuid::Uuid::parse_str(id).ok())
            })
            .collect::<Vec<_>>();
        if index < failing_adapters.len() {
            let id = failing_adapters[index];
            self.switch_tab(Tab::Ingress);
            self.selected = self
                .adapters
                .iter()
                .position(|adapter| adapter.id == id)
                .unwrap_or(0);
            return;
        }
        index -= failing_adapters.len();
        if index < self.skipped_schedules.len().min(10) {
            let id = self.skipped_schedules[index].0;
            self.switch_tab(Tab::Schedules);
            self.selected = self
                .schedule_entries()
                .iter()
                .position(|entry| entry.id() == Some(id))
                .unwrap_or(0);
            return;
        }
        index = index.saturating_sub(self.skipped_schedules.len().min(10));
        let overdue = self
            .schedule_entries()
            .into_iter()
            .filter(|entry| {
                entry.enabled()
                    && entry
                        .next_execution()
                        .is_some_and(|at| at < chrono::Utc::now())
            })
            .take(10)
            .collect::<Vec<_>>();
        if let Some(entry) = overdue.get(index) {
            let id = entry.id();
            self.switch_tab(Tab::Schedules);
            self.selected = self
                .schedule_entries()
                .iter()
                .position(|candidate| candidate.id() == id)
                .unwrap_or(0);
        }
    }

    pub(super) fn log_lines(&self) -> Vec<Line<'static>> {
        if self.logs.is_empty() {
            return vec![Line::raw(
                "No matching centralized runtime logs are available.",
            )];
        }
        self.logs
            .iter()
            .map(|record| {
                let mut parser = crate::ansi::AnsiParser::default();
                let mut message = parser.parse_line(&record.message).to_ratatui_line();
                let color = match record.level.to_ascii_lowercase().as_str() {
                    "error" => Color::LightRed,
                    "warn" | "warning" => Color::LightYellow,
                    "debug" | "trace" => Color::DarkGray,
                    _ => Color::Gray,
                };
                let mut spans = vec![
                    Span::styled(
                        record.occurred_at.format("%H:%M:%S").to_string(),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::raw(" "),
                    Span::styled(
                        format!("{:<5}", record.level),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(format!(" {:<18} ", record.source)),
                ];
                spans.append(&mut message.spans);
                Line::from(spans)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
