use super::*;
use runinator_models::pipelines::PipelineRunDetail;
use runinator_models::workflow_vm::{
    WorkflowEffect, WorkflowEffectOutput, WorkflowJournalEntry, WorkflowJournalRecord,
    WorkflowVmCursor,
};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub(super) struct RunProgress {
    pub(super) id: uuid::Uuid,
    pub(super) kind: ProgressKind,
    pub(super) mode: ProgressMode,
    pub(super) rows: Vec<ProgressRow>,
    pub(super) summary: Vec<String>,
    pub(super) json: Vec<String>,
    pub(super) effects: Vec<WorkflowEffect>,
    pub(super) journal: Vec<WorkflowJournalRecord>,
    pub(super) inspection: Option<Vec<String>>,
    pub(super) inspection_scroll: u16,
    pub(super) artifacts: Vec<(uuid::Uuid, uuid::Uuid)>,
    pub(super) artifact_selected: usize,
    pub(super) download_path: Option<String>,
    pub(super) pending_overwrite: Option<String>,
    pub(super) selected: usize,
    pub(super) stale: bool,
    pub(super) updated_at: Instant,
    pub(super) updated_ms: i64,
}

impl RunProgress {
    pub(super) async fn load(
        client: &Client,
        id: uuid::Uuid,
        kind: ProgressKind,
    ) -> Result<Self, runinator_api::ApiError> {
        let (rows, summary, json, effects, journal) = match kind {
            ProgressKind::Workflow => {
                let (run, journal, effects, cursors) = tokio::try_join!(
                    client.fetch_workflow_run(id),
                    client.fetch_workflow_journal(id),
                    client.fetch_workflow_effects(id),
                    client.fetch_workflow_vm_cursors(id),
                )?;
                let rows = Self::workflow_rows(&run, &journal, &effects, &cursors);
                let summary = vec![
                    format!("Workflow run: {} · {}", run.id, run.status.as_str()),
                    format!(
                        "Workflow: {}",
                        run.workflow_snapshot.as_ref().map_or_else(
                            || run.workflow_id.to_string(),
                            |workflow| workflow.name.clone()
                        )
                    ),
                    format!(
                        "Created: {} · started: {}",
                        run.created_at,
                        run.started_at
                            .map_or_else(|| "not started".into(), |at| at.to_string())
                    ),
                    format!(
                        "Finished: {}",
                        run.finished_at
                            .map_or_else(|| "active".into(), |at| at.to_string())
                    ),
                    format!(
                        "Journal entries: {} · effects: {} · cursors: {}",
                        journal.len(),
                        effects.len(),
                        cursors.len()
                    ),
                    format!("Message: {}", run.message.as_deref().unwrap_or("none")),
                    if run.workflow_snapshot.is_some() {
                        "Full topology from frozen workflow snapshot.".into()
                    } else {
                        "Frozen snapshot unavailable; only recorded execution path is shown. Pending topology is unavailable.".into()
                    },
                    "Workflow effect bars use durable receipt times; historical claim/start times are not retained, so an exact waiting/active split is unavailable after settlement.".into(),
                    run.pipeline_run_id
                        .map(|parent| {
                            format!(
                                "Pipeline member; use parent pipeline run {parent} for controls."
                            )
                        })
                        .unwrap_or_default(),
                ];
                let json = serde_json::to_string_pretty(&serde_json::json!({"run": run, "journal": journal, "effects": effects, "cursors": cursors})).unwrap_or_default();
                (rows, summary, json, effects, journal)
            }
            ProgressKind::Pipeline => {
                let detail = client.fetch_pipeline_run(id).await?;
                let rows = Self::pipeline_rows(&detail);
                let summary = vec![
                    format!(
                        "Pipeline run: {} · {}",
                        detail.run.id,
                        detail.run.status.as_str()
                    ),
                    format!(
                        "Pipeline: {}",
                        detail.run.pipeline_snapshot.as_ref().map_or_else(
                            || detail.run.pipeline_id.to_string(),
                            |pipeline| pipeline.name.clone()
                        )
                    ),
                    format!(
                        "Created: {} · started: {}",
                        detail.run.created_at,
                        detail
                            .run
                            .started_at
                            .map_or_else(|| "not started".into(), |at| at.to_string())
                    ),
                    format!(
                        "Finished: {}",
                        detail
                            .run
                            .finished_at
                            .map_or_else(|| "active".into(), |at| at.to_string())
                    ),
                    format!(
                        "Attempts: {} · member runs: {} · edges: {}",
                        detail.attempts.len(),
                        detail.members.len(),
                        detail.edges.len()
                    ),
                    format!(
                        "Message: {}",
                        detail.run.message.as_deref().unwrap_or("none")
                    ),
                    if detail.run.pipeline_snapshot.is_some() {
                        "Full topology from frozen pipeline snapshot.".into()
                    } else {
                        "Frozen snapshot unavailable; only recorded member attempts are shown. Pending topology is unavailable.".into()
                    },
                    detail
                        .run
                        .orchestration_binding_id
                        .map(|mission| {
                            format!("Mission-managed epoch; use Missions ({mission}) for controls.")
                        })
                        .unwrap_or_default(),
                ];
                let json = serde_json::to_string_pretty(&detail).unwrap_or_default();
                (rows, summary, json, Vec::new(), Vec::new())
            }
        };
        Ok(Self {
            id,
            kind,
            mode: ProgressMode::Graph,
            rows,
            summary,
            json: json.lines().map(str::to_owned).collect(),
            effects,
            journal,
            inspection: None,
            inspection_scroll: 0,
            artifacts: Vec::new(),
            artifact_selected: 0,
            download_path: None,
            pending_overwrite: None,
            selected: 0,
            stale: false,
            updated_at: Instant::now(),
            updated_ms: now_ms(),
        })
    }

    pub(super) async fn refresh(&mut self, client: &Client) {
        match tokio::time::timeout(
            Duration::from_secs(4),
            Self::load(client, self.id, self.kind),
        )
        .await
        {
            Ok(Ok(mut current)) => {
                current.mode = self.mode;
                let count = match self.mode {
                    ProgressMode::Graph | ProgressMode::Gantt => current.rows.len(),
                    ProgressMode::Summary => current.summary.len(),
                    ProgressMode::Json => current.json.len(),
                    ProgressMode::Help => PROGRESS_HELP.len(),
                };
                current.selected = self.selected.min(count.saturating_sub(1));
                current.inspection = self.inspection.take();
                current.inspection_scroll = self.inspection_scroll;
                current.artifacts = std::mem::take(&mut self.artifacts);
                current.artifact_selected = self.artifact_selected;
                current.download_path = self.download_path.take();
                current.pending_overwrite = self.pending_overwrite.take();
                *self = current;
            }
            _ => self.stale = true,
        }
    }

    pub(super) async fn inspect_selected(&mut self, client: &Client) {
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        let mut lines = vec![row.detail(self.current_ms())];
        self.artifacts.clear();
        self.artifact_selected = 0;
        let journal_key = row.effect_id.map_or_else(
            || row.name.split([' ', '[']).next().unwrap_or("").to_string(),
            |id| id.to_string(),
        );
        for record in &self.journal {
            let description = format!("{:?}", record.entry);
            if !journal_key.is_empty() && description.contains(&journal_key) {
                lines.push(format!("{} · {description}", record.created_at));
            }
        }
        if let Some(effect_id) = row.effect_id {
            if let Some(effect) = self.effects.iter().find(|effect| effect.id == effect_id) {
                lines.push(format!("Effect {} · attempt {}", effect.id, effect.attempt));
                lines.push(format!(
                    "Request: {}",
                    serde_json::to_string(&effect.request).unwrap_or_default()
                ));
                lines.push(format!(
                    "Result: {}",
                    serde_json::to_string(&effect.result).unwrap_or_default()
                ));
            }
            match client.fetch_workflow_effect_output(effect_id).await {
                Ok(events) => {
                    for event in events {
                        match event.output {
                            WorkflowEffectOutput::Chunk { stream, content } => {
                                lines.push(format!("{stream}: {:?}", content))
                            }
                            WorkflowEffectOutput::Artifact { artifact } => {
                                self.artifacts.push((effect_id, event.event_id));
                                lines.push(format!(
                                    "Artifact {}: {}",
                                    self.artifacts.len(),
                                    artifact
                                ));
                            }
                            WorkflowEffectOutput::Progress { kind, payload } => {
                                lines.push(format!("Progress {kind}: {payload}"))
                            }
                            WorkflowEffectOutput::TerminalInteraction { interaction } => {
                                lines.push(format!("Interaction: {:?}", interaction))
                            }
                        }
                    }
                }
                Err(error) => lines.push(format!("Output unavailable: {error}")),
            }
        }
        if !self.artifacts.is_empty() {
            lines.push("Select artifact 1-9, then d to download".into());
        }
        self.inspection = Some(lines);
        self.inspection_scroll = 0;
    }

    pub(super) async fn save_artifact(&mut self, client: &Client, path: &str, overwrite: bool) {
        let Some((effect, event)) = self.artifacts.get(self.artifact_selected).copied() else {
            return;
        };
        if path.trim().is_empty() {
            self.inspection
                .get_or_insert_with(Vec::new)
                .push("A destination path is required".into());
            return;
        }
        let target = std::path::Path::new(path);
        if target.exists() && !overwrite {
            self.pending_overwrite = Some(path.to_string());
            return;
        }
        match client
            .download_workflow_effect_artifact(effect, event)
            .await
        {
            Ok(bytes) => {
                let result = if overwrite {
                    std::fs::write(target, &bytes)
                } else {
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(target)
                        .and_then(|mut file| std::io::Write::write_all(&mut file, &bytes))
                };
                self.inspection
                    .get_or_insert_with(Vec::new)
                    .push(match result {
                        Ok(()) => format!("Saved artifact to {}", target.display()),
                        Err(error) => format!("Artifact save failed: {error}"),
                    });
            }
            Err(error) => self
                .inspection
                .get_or_insert_with(Vec::new)
                .push(format!("Artifact download failed: {error}")),
        }
    }

    fn workflow_rows(
        run: &WorkflowRun,
        journal: &[WorkflowJournalRecord],
        effects: &[WorkflowEffect],
        cursors: &[WorkflowVmCursor],
    ) -> Vec<ProgressRow> {
        let mut rows = Vec::new();
        let mut indexes = HashMap::new();
        if let Some(snapshot) = &run.workflow_snapshot {
            for node in &snapshot.definition.nodes {
                let mut links = Vec::new();
                for (label, target) in [
                    ("next", &node.transitions.next),
                    ("success", &node.transitions.on_success),
                    ("failure", &node.transitions.on_failure),
                    ("timeout", &node.transitions.on_timeout),
                    ("reject", &node.transitions.on_reject),
                ] {
                    if let Some(target) = target {
                        links.push(format!("{label} → {}", target.as_str()));
                    }
                }
                for (index, branch) in node.transitions.branches.iter().enumerate() {
                    links.push(format!("branch {} → {}", index + 1, branch.target.as_str()));
                }
                indexes.insert(node.id.clone(), rows.len());
                rows.push(ProgressRow {
                    effect_id: None,
                    member_run_id: None,
                    name: format!("{} [{:?}]", node.id, node.kind),
                    status: "pending".into(),
                    links: links.join(" · "),
                    visits: 0,
                    attempt: None,
                    error: None,
                    created_ms: None,
                    active_ms: None,
                    finished_ms: None,
                    timed: false,
                });
            }
        }
        let mut previous: Option<String> = None;
        for record in journal {
            let WorkflowJournalEntry::NodeEntered { node_id, .. } = &record.entry else {
                continue;
            };
            let index = *indexes.entry(node_id.clone()).or_insert_with(|| {
                let index = rows.len();
                rows.push(ProgressRow {
                    effect_id: None,
                    member_run_id: None,
                    name: node_id.clone(),
                    status: "visited".into(),
                    links: String::new(),
                    visits: 0,
                    attempt: None,
                    error: None,
                    created_ms: None,
                    active_ms: None,
                    finished_ms: None,
                    timed: false,
                });
                index
            });
            let row = &mut rows[index];
            row.visits += 1;
            row.status = "visited".into();
            row.created_ms
                .get_or_insert(record.created_at.saturating_mul(1000));
            if run.workflow_snapshot.is_none()
                && let Some(from) = previous.as_deref()
                && let Some(source) = indexes.get(from).copied()
            {
                let link = format!("observed → {node_id}");
                if !rows[source].links.contains(&link) {
                    if !rows[source].links.is_empty() {
                        rows[source].links.push_str(" · ");
                    }
                    rows[source].links.push_str(&link);
                }
            }
            previous = Some(node_id.clone());
        }
        for effect in effects {
            let fallback = format!("effect {} (unmapped)", effect.id);
            let node_id = effect.node_id.as_deref().unwrap_or(&fallback);
            let index = *indexes.entry(node_id.to_string()).or_insert_with(|| {
                let index = rows.len();
                rows.push(ProgressRow {
                    effect_id: None,
                    member_run_id: None,
                    name: node_id.to_string(),
                    status: "visited".into(),
                    links: String::new(),
                    visits: 0,
                    attempt: None,
                    error: None,
                    created_ms: None,
                    active_ms: None,
                    finished_ms: None,
                    timed: false,
                });
                index
            });
            let row = &mut rows[index];
            row.status = format!("{:?}", effect.status).to_lowercase();
            row.attempt = Some(effect.attempt);
            row.error = effect.message.clone();
            rows.push(ProgressRow {
                effect_id: Some(effect.id),
                member_run_id: None,
                name: format!("  ↳ {} effect #{}", node_id, effect.attempt),
                status: format!("{:?}", effect.status).to_lowercase(),
                links: String::new(),
                visits: 1,
                attempt: Some(effect.attempt),
                error: effect.message.clone(),
                created_ms: Some(effect.created_at.saturating_mul(1000)),
                active_ms: (effect.current_executor_replica_id.is_some()
                    && effect.updated_at > effect.created_at)
                    .then_some(effect.updated_at.saturating_mul(1000)),
                finished_ms: effect.finished_at.map(|at| at.saturating_mul(1000)),
                timed: true,
            });
        }
        for record in journal {
            let WorkflowJournalEntry::EffectRetryScheduled {
                effect_id,
                attempt,
                available_at,
            } = &record.entry
            else {
                continue;
            };
            let Some(effect) = effects.iter().find(|effect| effect.id == *effect_id) else {
                continue;
            };
            let fallback = format!("effect {} (unmapped)", effect.id);
            let node_id = effect.node_id.as_deref().unwrap_or(&fallback);
            rows.push(ProgressRow {
                effect_id: None,
                member_run_id: None,
                name: format!("  ↳ {} retry #{} backoff", node_id, attempt),
                status: "waiting".into(),
                links: String::new(),
                visits: 1,
                attempt: Some(*attempt),
                error: None,
                created_ms: Some(record.created_at.saturating_mul(1000)),
                active_ms: None,
                finished_ms: Some(available_at.saturating_mul(1000)),
                timed: true,
            });
        }
        for cursor in cursors {
            let Some(node_id) = cursor.node_id.as_deref() else {
                continue;
            };
            let index = *indexes.entry(node_id.to_string()).or_insert_with(|| {
                let index = rows.len();
                rows.push(ProgressRow {
                    effect_id: None,
                    member_run_id: None,
                    name: node_id.to_string(),
                    status: "visited".into(),
                    links: String::new(),
                    visits: 0,
                    attempt: None,
                    error: None,
                    created_ms: None,
                    active_ms: None,
                    finished_ms: None,
                    timed: false,
                });
                index
            });
            if !cursor.status.is_terminal() {
                rows[index].status = format!("{:?}", cursor.status).to_lowercase();
            }
        }
        for record in journal {
            let WorkflowJournalEntry::Failed {
                node_id: Some(node_id),
                message,
                ..
            } = &record.entry
            else {
                continue;
            };
            let index = *indexes.entry(node_id.clone()).or_insert_with(|| {
                let index = rows.len();
                rows.push(ProgressRow {
                    effect_id: None,
                    member_run_id: None,
                    name: node_id.clone(),
                    status: "failed".into(),
                    links: String::new(),
                    visits: 0,
                    attempt: None,
                    error: None,
                    created_ms: None,
                    active_ms: None,
                    finished_ms: None,
                    timed: false,
                });
                index
            });
            rows[index].status = "failed".into();
            rows[index].error = Some(message.clone());
        }
        rows
    }

    fn pipeline_rows(detail: &PipelineRunDetail) -> Vec<ProgressRow> {
        let mut rows = Vec::new();
        let mut indexes = HashMap::new();
        if let Some(snapshot) = &detail.run.pipeline_snapshot {
            for member in &snapshot.graph.members {
                let links = snapshot
                    .graph
                    .links
                    .iter()
                    .filter(|link| link.from == member.key)
                    .map(|link| {
                        format!(
                            "{} → {}{}",
                            link.on.as_str(),
                            link.to,
                            if link.enabled { "" } else { " (disabled)" }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                indexes.insert(member.key.clone(), rows.len());
                rows.push(ProgressRow {
                    effect_id: None,
                    member_run_id: None,
                    name: member.key.clone(),
                    status: "pending".into(),
                    links,
                    visits: 0,
                    attempt: None,
                    error: None,
                    created_ms: None,
                    active_ms: None,
                    finished_ms: None,
                    timed: false,
                });
            }
        }
        for attempt in &detail.attempts {
            let index = *indexes
                .entry(attempt.member_key.clone())
                .or_insert_with(|| {
                    let index = rows.len();
                    rows.push(ProgressRow {
                        effect_id: None,
                        member_run_id: None,
                        name: attempt.member_key.clone(),
                        status: "pending".into(),
                        links: String::new(),
                        visits: 0,
                        attempt: None,
                        error: None,
                        created_ms: None,
                        active_ms: None,
                        finished_ms: None,
                        timed: false,
                    });
                    index
                });
            let row = &mut rows[index];
            row.visits += 1;
            if row
                .attempt
                .is_none_or(|previous| attempt.attempt >= i64::from(previous))
            {
                row.status = attempt.status.as_str().into();
                row.attempt = u32::try_from(attempt.attempt).ok();
                row.error = attempt.message.clone();
            }
            rows.push(ProgressRow {
                effect_id: None,
                member_run_id: attempt.workflow_run_id,
                name: format!("  ↳ {} attempt #{}", attempt.member_key, attempt.attempt),
                status: attempt.status.as_str().into(),
                links: String::new(),
                visits: 1,
                attempt: u32::try_from(attempt.attempt).ok(),
                error: attempt.message.clone(),
                created_ms: Some(attempt.created_at.timestamp_millis()),
                active_ms: attempt.started_at.map(|at| at.timestamp_millis()),
                finished_ms: attempt.finished_at.map(|at| at.timestamp_millis()),
                timed: true,
            });
        }
        rows
    }

    pub(super) fn current_ms(&self) -> i64 {
        if self.stale {
            self.updated_ms
        } else {
            now_ms()
        }
    }

    pub(super) fn draw(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        if let Some(lines) = &self.inspection {
            frame.render_widget(
                Paragraph::new(lines.join("\n"))
                    .scroll((self.inspection_scroll, 0))
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title(" Investigation · 1-9 artifact · d download · Esc graph "),
                    ),
                area,
            );
            return;
        }
        let freshness = if self.stale {
            "STALE · last successful data"
        } else if self.updated_at.elapsed() > Duration::from_secs(6) {
            "stale age · refresh pending"
        } else {
            "live"
        };
        let kind = match self.kind {
            ProgressKind::Workflow => "Workflow",
            ProgressKind::Pipeline => "Pipeline",
        };
        let title = if area.width < 75 {
            format!(" {kind} · {} · {freshness} ", self.mode.name())
        } else {
            format!(
                " {kind} {} · {} · {freshness} · g graph · t gantt · s summary · F2 JSON · Esc back ",
                self.id,
                self.mode.name()
            )
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(super::theme::border(true))
            .title(title);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        if self.mode == ProgressMode::Help {
            frame.render_widget(
                Paragraph::new(
                    PROGRESS_HELP
                        .iter()
                        .skip(self.selected)
                        .take(usize::from(inner.height))
                        .copied()
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                inner,
            );
            return;
        }
        if self.mode == ProgressMode::Json {
            let start = self.selected.min(self.json.len().saturating_sub(1));
            frame.render_widget(
                Paragraph::new(
                    self.json
                        .iter()
                        .skip(start)
                        .take(usize::from(inner.height))
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                inner,
            );
            return;
        }
        if self.mode == ProgressMode::Summary {
            let start = self.selected.min(self.summary.len().saturating_sub(1));
            frame.render_widget(
                Paragraph::new(
                    self.summary
                        .iter()
                        .skip(start)
                        .take(usize::from(inner.height))
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                inner,
            );
            return;
        }
        let [list_area, detail_area] =
            Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(inner);
        let visible = usize::from(list_area.height).max(1);
        let start = self.selected.saturating_sub(visible.saturating_sub(1));
        let lines = self
            .rows
            .iter()
            .enumerate()
            .skip(start)
            .take(visible)
            .map(|(index, row)| {
                let text = if self.mode == ProgressMode::Graph {
                    format!(
                        "{} {:<12} {}{}",
                        if row.status == "pending" {
                            "○"
                        } else if row.status == "failed" {
                            "✕"
                        } else {
                            "●"
                        },
                        row.status,
                        row.name,
                        if row.links.is_empty() {
                            String::new()
                        } else {
                            format!("  [{}]", row.links)
                        }
                    )
                } else if inner.width < 65 {
                    format!("{} · {}", row.name, row.detail(self.current_ms()))
                } else {
                    format!(
                        "{:<26} {}",
                        row.name,
                        self.gantt_bar(row, usize::from(inner.width.saturating_sub(30)))
                    )
                };
                ListItem::new(text).style(if index == self.selected {
                    super::theme::selected()
                } else {
                    Style::default()
                })
            })
            .collect::<Vec<_>>();
        frame.render_widget(List::new(lines), list_area);
        if let Some(row) = self.rows.get(self.selected) {
            let detail = if self.mode == ProgressMode::Graph && !row.links.is_empty() {
                format!("{}\nlinks: {}", row.detail(self.current_ms()), row.links)
            } else {
                row.detail(self.current_ms())
            };
            frame.render_widget(
                Paragraph::new(detail).style(Style::default().fg(Color::Cyan)),
                detail_area,
            );
        }
    }

    fn gantt_bar(&self, row: &ProgressRow, width: usize) -> String {
        let width = width.clamp(4, 120);
        let starts = self.rows.iter().filter_map(|row| row.created_ms).min();
        let Some(min) = starts else {
            return "· pending".into();
        };
        let max = self
            .rows
            .iter()
            .filter_map(|row| {
                row.finished_ms.or_else(|| {
                    row.created_ms
                        .filter(|_| row.timed)
                        .map(|_| self.current_ms())
                })
            })
            .max()
            .unwrap_or(min + 1)
            .max(min + 1);
        let position = |at: i64| -> usize {
            (((at.saturating_sub(min)) as f64 / (max - min) as f64) * (width - 1) as f64).round()
                as usize
        };
        let Some(start) = row.created_ms else {
            return "· pending".into();
        };
        let mut cells = vec![' '; width];
        if !row.timed {
            cells[position(start).min(width - 1)] = '│';
            return cells.into_iter().collect();
        }
        let wait_end = row
            .active_ms
            .unwrap_or_else(|| row.finished_ms.unwrap_or(self.current_ms()))
            .max(start);
        let end = row.finished_ms.unwrap_or(self.current_ms()).max(wait_end);
        for cell in cells
            .iter_mut()
            .take(position(wait_end).min(width - 1) + 1)
            .skip(position(start).min(width - 1))
        {
            *cell = '░';
        }
        if row.active_ms.is_some() {
            for cell in cells
                .iter_mut()
                .take(position(end).min(width - 1) + 1)
                .skip(position(wait_end).min(width - 1))
            {
                *cell = '█';
            }
        }
        cells.into_iter().collect()
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

const PROGRESS_HELP: [&str; 8] = [
    "g: full topology graph with pending nodes and labeled links",
    "t: proportional Gantt chart; narrow terminals show durations",
    "s: readable run summary and snapshot availability",
    "F2: complete JSON including durable execution records",
    "j/k or arrows: select graph/chart rows or scroll text",
    "r: refresh this run now; detail also refreshes every two seconds",
    "Stale data remains visible; live bars freeze on refresh failure",
    "Esc: return to the run list (or close this help)",
];

#[cfg(test)]
#[path = "run_progress_tests.rs"]
mod tests;
