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
    pub(super) missions: Vec<OrchestrationBinding>,
    pub(super) mission_recipes: Vec<Pipeline>,
    pub(super) approvals: Vec<Value>,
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
            missions: Vec::new(),
            mission_recipes: Vec::new(),
            approvals: Vec::new(),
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
        if let Some(progress) = &mut self.progress {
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
                }
                KeyCode::F(2) if self.detail_json.is_some() => {
                    self.detail_raw = !self.detail_raw;
                    self.detail_scroll = 0;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.detail_scroll = self.detail_scroll.saturating_add(1)
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.detail_scroll = self.detail_scroll.saturating_sub(1)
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
                | InputMode::LaunchJson(buffer)
                | InputMode::PipelineLaunchJson(buffer)
                | InputMode::MissionRecipe(buffer) => buffer,
                InputMode::LaunchForm(form) => &mut form.buffer,
                InputMode::PipelineLaunchForm(form) => &mut form.buffer,
                InputMode::MissionLaunchForm(form) => &mut form.buffer,
                InputMode::ReplayStep { buffer, .. } => buffer,
                InputMode::MissionSteer { buffer, .. } => buffer,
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
                            self.selected = 0;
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
                self.tab = self.tab.next();
                self.selected = 0;
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.tab = self.tab.previous();
                self.selected = 0;
            }
            KeyCode::Char('h') if self.tab == Tab::WorkflowRuns => {
                self.workflow_history = !self.workflow_history;
                self.selected = 0;
                self.status = if self.workflow_history {
                    "showing workflow run history"
                } else {
                    "showing non-terminal workflow runs"
                }
                .into();
            }
            KeyCode::Char('h') if self.tab == Tab::PipelineRuns => {
                self.pipeline_history = !self.pipeline_history;
                self.selected = 0;
                self.status = if self.pipeline_history {
                    "showing pipeline run history"
                } else {
                    "showing non-terminal pipeline runs"
                }
                .into();
            }
            KeyCode::Down | KeyCode::Char('j') => self.selected = self.selected.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => self.selected = self.selected.saturating_sub(1),
            KeyCode::Char('/') => self.input = Some(InputMode::Search(self.query.clone())),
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
        Ok(false)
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
                "Enter: inspect the selected item; F2: toggle complete JSON when available".into(),
                "/: search; r: refresh; q / Esc: close".into(),
                "Workflows: n guided launch, F2 advanced JSON launch, e enable/disable".into(),
                "Pipelines: n guided launch (mission recipes use ingress), F2 advanced JSON, e enable/disable".into(),
                "Components: + / - scale a manageable group".into(),
                "Workflow/Pipeline Runs: h completed history; Enter live progress; p pause, u resume, x cancel".into(),
                "Workflow Runs: y replay, e replay from step; member runs use their parent pipeline".into(),
                "Progress: g graph, t Gantt, s summary, F2 JSON, j/k rows, Esc list".into(),
                "Mission-managed pipeline epochs use Missions for controls".into(),
                "Missions: n launch, s steer, x cancel".into(),
                "Attention: a approve, r reject".into(),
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
        let lines = vec![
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
        self.pipeline_runs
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
        self.runs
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
            Some(InputMode::LaunchJson(value)) => format!("advanced workflow input JSON: {value}_  · Enter launch · Esc cancel"),
            Some(InputMode::PipelineLaunchJson(value)) => format!("advanced pipeline input JSON: {value}_  · Enter launch · Esc cancel"),
            Some(InputMode::LaunchForm(form)) => format!("{}  · Enter next · Esc cancel", form.prompt()),
            Some(InputMode::PipelineLaunchForm(form)) => format!("{}  · Enter next · Esc cancel", form.prompt()),
            Some(InputMode::MissionRecipe(value)) => format!("mission recipe name or key: {value}_ · Enter select · Esc cancel"),
            Some(InputMode::MissionLaunchForm(form)) => format!("{} · Enter next · Esc cancel", form.prompt()),
            Some(InputMode::ReplayStep { buffer, .. }) => format!("replay from step id: {buffer}_ · Enter review · Esc cancel"),
            Some(InputMode::MissionSteer { buffer, .. }) => format!("steer mission: {buffer}_ · Enter send · Esc cancel"),
            Some(InputMode::Confirm(confirm)) => confirm.prompt(),
            None if self.progress.is_some() => "g graph · t Gantt · s summary · F2 JSON · ? help · j/k select/scroll · r refresh · Esc list".into(),
            None if self.tab == Tab::Workflows => "n guided launch · F2 advanced input · e enable/disable · Enter inspect · Tab views · ? help".into(),
            None if self.tab == Tab::Pipelines => "n guided launch/mission ingress · F2 advanced input · e enable/disable · Enter inspect · Tab views".into(),
            None if self.tab == Tab::WorkflowRuns => "h history · Enter progress · p pause · u resume · x cancel · y replay · e replay step · Tab views".into(),
            None if self.tab == Tab::PipelineRuns => "h history · Enter progress · p pause · u resume · x cancel · Tab views".into(),
            None if self.tab == Tab::Missions => "n start recipe · j/k select · Enter inspect · s steer · x cancel · / search · r refresh · q quit".into(),
            None if self.tab == Tab::Attention => "j/k select · a approve · r reject · / search · q quit".into(),
            None if self.tab == Tab::Logs => "j/k scroll · / text search · 1 all · 2 error · 3 warn · 4 info · 5 debug · Space pause · f follow · q quit".into(),
            None => "Tab/←/→ views · j/k select · Enter inspect · ? help · / search · r refresh · q quit".into(),
        };
        frame.render_widget(
            Paragraph::new(prompt).style(Style::default().fg(Color::DarkGray)),
            footer,
        );
    }

    pub(super) fn draw_body(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        if let Some(progress) = &self.progress {
            progress.draw(frame, area);
            return;
        }
        if let Some((title, lines)) = &self.detail {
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
        let lines = match self.tab {
            Tab::Overview => self.overview_lines(),
            Tab::Components => self.component_lines(),
            Tab::Workflows => self.workflow_lines(),
            Tab::Pipelines => self.pipeline_lines(),
            Tab::WorkflowRuns => self.run_lines(),
            Tab::PipelineRuns => self.pipeline_run_lines(),
            Tab::Missions => self.mission_lines(),
            Tab::Attention => self.approval_lines(),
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
                        _ => format!(" {} ", self.tab.name()),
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
