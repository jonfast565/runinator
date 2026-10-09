use super::*;
use super::{action::Action, screen_layout::ScreenLayout, theme};
use crate::shell;
use ratatui::{
    layout::Rect,
    widgets::{Cell, Row, Table, Wrap},
};

pub(super) const NAVIGATION: [(Option<Tab>, &str); 16] = [
    (None, "LAUNCH"),
    (Some(Tab::Workflows), "Workflows"),
    (Some(Tab::Pipelines), "Pipelines"),
    (Some(Tab::Missions), "Missions"),
    (None, "TRACK"),
    (Some(Tab::WorkflowRuns), "Workflow Runs"),
    (Some(Tab::PipelineRuns), "Pipeline Runs"),
    (Some(Tab::Attention), "Attention"),
    (None, "OPERATE"),
    (Some(Tab::Overview), "Overview"),
    (Some(Tab::Components), "Components"),
    (Some(Tab::Schedules), "Schedules"),
    (Some(Tab::Ingress), "Ingress"),
    (Some(Tab::Diagnostics), "Diagnostics"),
    (Some(Tab::Logs), "Logs"),
    (Some(Tab::System), "System"),
];

impl State {
    pub(super) fn is_detail(&self) -> bool {
        matches!(self.input, Some(InputMode::Form(_) | InputMode::Command(_)))
            || self.detail.is_some()
            || self.progress.is_some()
            || self.active_adapter.is_some()
    }

    pub(super) fn layout(&self, area: Rect) -> ScreenLayout {
        ScreenLayout::new(area, self.is_detail())
    }

    pub(super) fn selected_id(&self) -> Option<String> {
        self.row_ids().get(self.selected).cloned()
    }

    fn row_ids(&self) -> Vec<String> {
        if self.active_adapter.is_some() {
            return self
                .adapter_deliveries
                .iter()
                .map(|v| v.id.to_string())
                .collect();
        }
        match self.tab {
            Tab::Workflows => self
                .filtered_workflows()
                .iter()
                .map(|v| v.id.map_or_else(|| v.name.clone(), |id| id.to_string()))
                .collect(),
            Tab::Pipelines => self
                .filtered_pipelines()
                .iter()
                .map(|v| v.id.map_or_else(|| v.name.clone(), |id| id.to_string()))
                .collect(),
            Tab::WorkflowRuns => self
                .filtered_runs()
                .iter()
                .map(|v| v.id.to_string())
                .collect(),
            Tab::PipelineRuns => self
                .filtered_pipeline_runs()
                .iter()
                .map(|v| v.id.to_string())
                .collect(),
            Tab::Missions => self
                .filtered_missions()
                .iter()
                .map(|v| v.id.to_string())
                .collect(),
            Tab::Attention => self
                .filtered_approvals()
                .iter()
                .map(|v| {
                    v.get("effect_id")
                        .map(ToString::to_string)
                        .unwrap_or_default()
                })
                .collect(),
            Tab::Schedules => self
                .schedule_entries()
                .iter()
                .map(|v| format!("{:?}", v.id()))
                .collect(),
            Tab::Ingress => self
                .filtered_adapters()
                .iter()
                .map(|v| v.id.to_string())
                .collect(),
            Tab::Components => self
                .filtered_local_components()
                .iter()
                .map(|v| format!("local:{}", v.id))
                .chain(
                    self.filtered_groups()
                        .iter()
                        .map(|v| format!("group:{}:{}", v.backend.as_str(), v.name)),
                )
                .chain(
                    self.filtered_replicas()
                        .iter()
                        .map(|v| format!("replica:{}", v.instance_id)),
                )
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn restore_selection(&mut self, id: Option<String>) {
        if let Some(index) = id.and_then(|id| self.row_ids().iter().position(|item| item == &id)) {
            self.selected = index;
        }
        self.clamp_selection();
    }

    pub(super) fn draw(&self, frame: &mut ratatui::Frame) {
        shell::background(frame);
        let layout = self.layout(frame.area());
        let connection = if !self.source_errors.is_empty() {
            "PARTIAL / STALE"
        } else if self.refreshed_at.is_none() {
            "CONNECTING"
        } else if self
            .refreshed_at
            .is_some_and(|at| at.elapsed() > Duration::from_secs(6))
        {
            "STALE"
        } else {
            "LIVE"
        };
        shell::header(
            frame,
            layout.header,
            &format!(
                "RUNINATOR / {} {}",
                self.tab.name().to_uppercase(),
                if self.busy { "[WORKING…]" } else { "" }
            ),
            &format!(
                "{} | {} | {connection}",
                self.server,
                self.organization_label()
            ),
        );
        let navigation: Vec<_> = NAVIGATION
            .iter()
            .map(|(tab, label)| (*label, *tab == Some(self.tab), tab.is_none()))
            .collect();
        shell::navigation(frame, layout.sidebar, &navigation, self.focus == 0);
        if let Some(InputMode::Command(query)) = &self.input {
            let choices = Action::palette(self, query);
            let visible = usize::from(layout.content.height.saturating_sub(2)).max(1);
            let start = self
                .palette_selected
                .saturating_sub(visible.saturating_sub(1));
            let rows = choices
                .iter()
                .enumerate()
                .skip(start)
                .take(visible)
                .map(|(index, action)| {
                    ListItem::new(format!(" {}  {}", action.label, action.hint)).style(
                        if index == self.palette_selected {
                            theme::selected()
                        } else {
                            theme::base()
                        },
                    )
                })
                .collect::<Vec<_>>();
            frame.render_widget(
                List::new(rows).block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(theme::border(true))
                        .title(format!(" COMMAND > {query}_ ")),
                ),
                layout.content,
            );
        } else if self.is_detail() || !self.draw_table(frame, layout.content) {
            self.draw_body(frame, layout.content);
        }
        if layout.preview.width > 0 {
            frame.render_widget(
                Paragraph::new(self.preview_text())
                    .wrap(Wrap { trim: false })
                    .style(theme::base().bg(theme::PANEL))
                    .scroll((self.preview_scroll, 0))
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_style(theme::border(self.focus == 2))
                            .title(" SELECTED / DETAIL "),
                    ),
                layout.preview,
            );
        }
        let status = match &self.input {
            Some(InputMode::Search(text)) => format!(" SEARCH > {text}_"),
            Some(InputMode::Command(_)) => {
                " Type to filter · arrows select · Enter opens · Esc back".into()
            }
            Some(InputMode::Confirm(confirm)) => confirm.prompt(),
            Some(InputMode::LaunchJson(text) | InputMode::PipelineLaunchJson(text)) => {
                format!(" Advanced JSON: {text}_")
            }
            Some(InputMode::RunFilter { buffer, .. }) => {
                format!(" Filter: {buffer}_ (status=failed from=YYYY-MM-DD to=YYYY-MM-DD)")
            }
            Some(InputMode::MissionRecipe(text)) => format!(" Recipe name or key: {text}_"),
            Some(InputMode::ReplayStep { buffer, .. }) => format!(" Replay from step: {buffer}_"),
            Some(InputMode::MissionSteer { buffer, .. }) => format!(" Message: {buffer}_"),
            _ => self
                .source_errors
                .get(self.tab.name())
                .or_else(|| {
                    matches!(
                        self.tab,
                        Tab::Components | Tab::Overview | Tab::System | Tab::Diagnostics
                    )
                    .then(|| self.source_errors.get("Local host"))
                    .flatten()
                })
                .map_or_else(
                    || format!(" {}", self.status),
                    |error| format!(" STALE: {error} · Ctrl-R retry"),
                ),
        };
        let status = if let Some(progress) = &self.progress {
            if let Some(path) = &progress.download_path {
                format!(" Destination: {path}_ · Enter save · Esc cancel")
            } else if progress.pending_overwrite.is_some() {
                " Overwrite existing file? y/N".into()
            } else {
                status
            }
        } else {
            status
        };
        shell::status(frame, layout.status, &status);
        for (rect, action) in self.footer_actions(layout.footer) {
            shell::action(frame, rect, action.hint, &action.label);
        }
    }

    pub(super) fn footer_actions(&self, area: Rect) -> Vec<(Rect, Action)> {
        let mut actions = Action::contextual(self);
        if self.input.is_none() && self.detail.is_none() && self.progress.is_none() {
            let menu = actions
                .iter()
                .position(|a| a.label == "Actions")
                .map(|index| actions.remove(index));
            if let Some(menu) = menu {
                actions.insert(0, menu);
            }
        }
        shell::command_areas(area, &actions)
            .into_iter()
            .zip(actions)
            .filter(|(rect, _)| rect.width > 0)
            .collect()
    }

    fn table_rows(&self) -> Option<(Vec<&'static str>, Vec<Vec<String>>)> {
        let enabled = |value| {
            if value {
                "enabled".to_string()
            } else {
                "disabled".to_string()
            }
        };
        Some(match self.tab {
            Tab::Workflows => (
                vec!["Name", "Status", "Version"],
                self.filtered_workflows()
                    .iter()
                    .map(|v| vec![v.name.clone(), enabled(v.enabled), v.version.to_string()])
                    .collect(),
            ),
            Tab::Pipelines => (
                vec!["Name", "Status", "Members"],
                self.filtered_pipelines()
                    .iter()
                    .map(|v| {
                        vec![
                            v.name.clone(),
                            enabled(v.enabled),
                            v.graph.members.len().to_string(),
                        ]
                    })
                    .collect(),
            ),
            Tab::WorkflowRuns => (
                vec!["Run", "Status", "Workflow"],
                self.filtered_runs()
                    .iter()
                    .map(|v| {
                        vec![
                            v.name.clone().unwrap_or_else(|| v.id.to_string()),
                            v.status.as_str().into(),
                            self.workflows
                                .iter()
                                .find(|w| w.id == Some(v.workflow_id))
                                .map_or_else(|| v.workflow_id.to_string(), |w| w.name.clone()),
                        ]
                    })
                    .collect(),
            ),
            Tab::PipelineRuns => (
                vec!["Run", "Status", "Pipeline"],
                self.filtered_pipeline_runs()
                    .iter()
                    .map(|v| {
                        vec![
                            v.id.to_string(),
                            v.status.as_str().into(),
                            self.pipelines
                                .iter()
                                .find(|p| p.id == Some(v.pipeline_id))
                                .map_or_else(|| v.pipeline_id.to_string(), |p| p.name.clone()),
                        ]
                    })
                    .collect(),
            ),
            Tab::Missions => (
                vec!["Mission", "Status", "Phase"],
                self.filtered_missions()
                    .iter()
                    .map(|v| {
                        vec![
                            v.correlation_key.clone(),
                            v.status.as_str().into(),
                            v.current_phase
                                .clone()
                                .unwrap_or_else(|| "between phases".into()),
                        ]
                    })
                    .collect(),
            ),
            Tab::Attention => (
                vec!["Request", "Status", "Effect"],
                self.filtered_approvals()
                    .iter()
                    .map(|v| {
                        vec![
                            v.get("prompt")
                                .or_else(|| v.get("message"))
                                .and_then(Value::as_str)
                                .unwrap_or("Approval requested")
                                .into(),
                            "pending".into(),
                            v.get("effect_id")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown")
                                .into(),
                        ]
                    })
                    .collect(),
            ),
            Tab::Components => {
                let mut rows: Vec<Vec<String>> = self
                    .filtered_local_components()
                    .iter()
                    .map(|v| vec![v.id.clone(), v.status.clone(), format!("local {}", v.kind)])
                    .collect();
                rows.extend(self.filtered_groups().iter().map(|v| {
                    vec![
                        v.name.clone(),
                        format!("{}/{} ready", v.available, v.desired),
                        v.kind.as_str().into(),
                    ]
                }));
                rows.extend(self.filtered_replicas().iter().map(|v| {
                    vec![
                        v.display_name
                            .clone()
                            .unwrap_or_else(|| v.instance_id.clone()),
                        format!("{:?}", v.status),
                        v.replica_type.as_str().into(),
                    ]
                }));
                (vec!["Component", "Status", "Kind"], rows)
            }
            Tab::Schedules => (
                vec!["Owner", "Status", "Next execution"],
                self.schedule_entries()
                    .iter()
                    .map(|entry| {
                        let name = match entry {
                            ScheduleEntry::Workflow(v) => self
                                .workflows
                                .iter()
                                .find(|w| w.id == Some(v.workflow_id))
                                .map(|v| v.name.clone()),
                            ScheduleEntry::Pipeline(v) => self
                                .pipelines
                                .iter()
                                .find(|w| w.id == Some(v.pipeline_id))
                                .map(|v| v.name.clone()),
                        }
                        .unwrap_or_else(|| entry.owner_id().to_string());
                        vec![
                            name,
                            enabled(entry.enabled()),
                            entry
                                .next_execution()
                                .map_or_else(|| "not scheduled".into(), |at| at.to_string()),
                        ]
                    })
                    .collect(),
            ),
            Tab::Ingress => (
                vec!["Adapter", "Status", "Kind"],
                self.filtered_adapters()
                    .iter()
                    .map(|v| vec![v.name.clone(), self.adapter_state(v).into(), v.kind.clone()])
                    .collect(),
            ),
            _ => return None,
        })
    }

    pub(super) fn table_header_rows(&self) -> u16 {
        if !self.is_detail() && self.table_rows().is_some() {
            1
        } else {
            0
        }
    }

    fn draw_table(&self, frame: &mut ratatui::Frame, area: Rect) -> bool {
        let Some((mut headings, rows)) = self.table_rows() else {
            return false;
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme::border(self.focus == 1))
            .title(format!(
                " {} · {} items{}{} ",
                self.tab.name(),
                rows.len(),
                match self.tab {
                    Tab::WorkflowRuns if self.workflow_history => " · history",
                    Tab::PipelineRuns if self.pipeline_history => " · history",
                    Tab::WorkflowRuns | Tab::PipelineRuns => " · active only",
                    _ => "",
                },
                if self.query.is_empty() {
                    String::new()
                } else {
                    format!(" · /{}", self.query)
                }
            ));
        if rows.is_empty() {
            let message = if let Some(error) = self.source_errors.get(self.tab.name()) {
                format!("Unable to load data: {error}\nCtrl-R retries the request.")
            } else if !self.source_updated.contains_key(self.tab.name()) {
                "Loading… You can navigate while data arrives.".into()
            } else if !self.query.is_empty() {
                "No matches. Press / to change or clear the search.".into()
            } else if self.tab == Tab::WorkflowRuns && !self.workflow_history
                || self.tab == Tab::PipelineRuns && !self.pipeline_history
            {
                "No active runs. Press h to show completed run history.".into()
            } else {
                "No items yet. F4 opens available actions; Ctrl-R refreshes.".into()
            };
            frame.render_widget(
                Paragraph::new(message)
                    .wrap(Wrap { trim: false })
                    .block(block),
                area,
            );
            return true;
        }
        let columns = if area.width < 64 { 2 } else { 3 };
        headings.truncate(columns);
        let visible = usize::from(area.height.saturating_sub(3)).max(1);
        let start = self.selected.saturating_sub(visible.saturating_sub(1));
        let rows = rows
            .into_iter()
            .enumerate()
            .skip(start)
            .take(visible)
            .map(|(index, values)| {
                Row::new(
                    values
                        .into_iter()
                        .take(columns)
                        .enumerate()
                        .map(|(column, value)| {
                            let style = if index == self.selected {
                                theme::selected()
                            } else if column == 1 {
                                theme::status(&value)
                            } else {
                                theme::base()
                            };
                            Cell::from(value).style(style)
                        }),
                )
                .style(if index == self.selected {
                    theme::selected()
                } else {
                    theme::base()
                })
            });
        let widths = if columns == 2 {
            vec![Constraint::Min(12), Constraint::Length(14)]
        } else {
            vec![
                Constraint::Percentage(45),
                Constraint::Length(14),
                Constraint::Min(10),
            ]
        };
        frame.render_widget(
            Table::new(rows, widths)
                .header(Row::new(headings).style(theme::heading()))
                .block(block),
            area,
        );
        true
    }

    fn preview_text(&self) -> String {
        match self.tab {
            Tab::Workflows => self.filtered_workflows().get(self.selected).map(|v| format!("{}\n\nVersion: {}\nStatus: {}\n\nInput: {}\n\nOutput: {}\n\nn Launch\nEnter inspect\nF2 advanced input", v.name, v.version, if v.enabled {"enabled"} else {"disabled"}, v.input_type.describe(), v.output_type.describe())),
            Tab::Pipelines => self.filtered_pipelines().get(self.selected).map(|v| format!("{}\n\n{} members\nStatus: {}\n\nn Launch\nEnter inspect", v.name, v.graph.members.len(), if v.enabled {"enabled"} else {"disabled"})),
            Tab::WorkflowRuns => self.filtered_runs().get(self.selected).map(|v| format!("{}\n\n{}\n\nCreated: {}\n\n{}\n\nEnter opens live progress", v.name.as_deref().unwrap_or("Workflow run"), v.status.as_str(), v.created_at, v.message.as_deref().unwrap_or(""))),
            Tab::PipelineRuns => self.filtered_pipeline_runs().get(self.selected).map(|v| format!("Pipeline run\n{}\n\n{}\n\nEnter opens live progress", v.id, v.status.as_str())),
            Tab::Missions => self.filtered_missions().get(self.selected).map(|v| format!("{}\n\n{}\nEpoch: {}\n\nEnter inspect · s steer", v.correlation_key, v.status.as_str(), v.current_epoch)),
            _ => Some(format!("{}\n\nEnter opens details.\nF4 lists available actions.\n\nTab changes focus.\nCtrl-Left/Right changes view.", self.tab.name())),
        }.unwrap_or_else(|| "Select an item to see its details.".into())
    }
}
