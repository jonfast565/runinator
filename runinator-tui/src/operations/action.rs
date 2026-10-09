use super::*;

pub(super) type Action = crate::command::Command<Tab>;

impl Action {
    pub(super) fn contextual(state: &State) -> Vec<Self> {
        use KeyCode::{Char, Enter, Esc, F};
        if state.busy {
            return vec![Self::key("Back", "Esc", Esc), Self::key("Help", "F1", F(1))];
        }
        if let Some(InputMode::Confirm(_)) = state.input {
            return vec![
                Self::key("Confirm", "Y", Char('y')),
                Self::key("Cancel", "Esc", Esc),
            ];
        }
        if matches!(state.input, Some(InputMode::Form(_))) {
            let mut submit = Self::key("Submit", "Ctrl-S", Char('s'));
            submit.key.modifiers = KeyModifiers::CONTROL;
            return vec![submit, Self::key("Cancel", "Esc", Esc)];
        }
        if state.input.is_some() && !matches!(state.input, Some(InputMode::Command(_))) {
            return vec![
                Self::key("Apply", "Enter", Enter),
                Self::key("Cancel", "Esc", Esc),
            ];
        }
        if let Some(progress) = &state.progress {
            if progress.download_path.is_some() || progress.pending_overwrite.is_some() {
                return vec![Self::key("Back", "Esc", Esc)];
            }
            if progress.inspection.is_some() {
                return vec![
                    Self::key("Download", "d", Char('d')),
                    Self::key("Back", "Esc", Esc),
                ];
            }
            let mut actions = vec![
                Self::key("Graph", "g", Char('g')),
                Self::key("Gantt", "t", Char('t')),
                Self::key("Summary", "s", Char('s')),
                Self::key("JSON", "F2", F(2)),
                Self::key("Back", "Esc", Esc),
            ];
            if matches!(progress.mode, ProgressMode::Graph | ProgressMode::Gantt) {
                actions.insert(0, Self::key("Investigate", "Enter", Enter));
            }
            actions.push(Self::key("Refresh", "r", Char('r')));
            return actions;
        }
        if state.schedule_detail.is_some() {
            return vec![
                Self::key("Open run", "o", Char('o')),
                Self::key("Older", "n", Char('n')),
                Self::key("JSON", "F2", F(2)),
                Self::key("Back", "Esc", Esc),
            ];
        }
        if state.detail.is_some() {
            let mut actions = vec![Self::key("Back", "Esc", Esc)];
            if state.detail_json.is_some() {
                actions.push(Self::key("JSON", "F2", F(2)));
            }
            return actions;
        }
        if state.active_adapter.is_some() {
            let mut actions = vec![
                Self::key("Attempts", "o", Char('o')),
                Self::key("Poll status", "p", Char('p')),
                Self::key("Back", "Esc", Esc),
                Self::key("Refresh", "r", Char('r')),
            ];
            if let Some(delivery) = state.adapter_deliveries.get(state.selected) {
                for (label, choice) in [("Acknowledge", 'a'), ("Retry", 't'), ("Discard", 'd')] {
                    if State::delivery_decision_allowed(delivery, choice) {
                        actions.insert(
                            2,
                            Self::key(
                                label,
                                match choice {
                                    'a' => "a",
                                    't' => "t",
                                    _ => "d",
                                },
                                Char(choice),
                            ),
                        );
                    }
                }
            }
            return actions;
        }
        let mut actions = match state.tab {
            Tab::Workflows | Tab::Pipelines => vec![
                Self::key("Launch", "n", Char('n')),
                Self::key("Inspect", "Enter", Enter),
                Self::key("Enable/disable", "e", Char('e')),
                Self::key("Advanced JSON", "F2", F(2)),
            ],
            Tab::WorkflowRuns | Tab::PipelineRuns => vec![
                Self::key("Progress", "Enter", Enter),
                Self::key("Filter", "f", Char('f')),
                Self::key(
                    if state.tab == Tab::WorkflowRuns && state.workflow_history
                        || state.tab == Tab::PipelineRuns && state.pipeline_history
                    {
                        "Active only"
                    } else {
                        "History"
                    },
                    "h",
                    Char('h'),
                ),
                Self::key("Pause", "p", Char('p')),
                Self::key("Resume", "u", Char('u')),
                Self::key("Cancel run", "x", Char('x')),
                Self::key("Next page", "n", Char('n')),
                Self::key("Previous page", "b", Char('b')),
                Self::key("Sort", "o", Char('o')),
            ],
            Tab::Missions => vec![
                Self::key("Start recipe", "n", Char('n')),
                Self::key("Inspect", "Enter", Enter),
                Self::key("Steer", "s", Char('s')),
                Self::key("Cancel mission", "x", Char('x')),
            ],
            Tab::Attention => vec![
                Self::key("Inspect", "Enter", Enter),
                Self::key("Approve", "a", Char('a')),
                Self::key("Reject", "r", Char('r')),
            ],
            Tab::Schedules => vec![
                Self::key("New cron", "n", Char('n')),
                Self::key("History", "Enter", Enter),
                Self::key("Edit", "e", Char('e')),
                Self::key("Enable/disable", "Space", Char(' ')),
            ],
            Tab::Components => vec![
                Self::key("Inspect", "Enter", Enter),
                Self::key("Scale up", "+", Char('+')),
                Self::key("Scale down", "-", Char('-')),
            ],
            Tab::Logs => vec![
                Self::key("Pause/follow", "Space", Char(' ')),
                Self::key("Follow", "f", Char('f')),
                Self::key("All levels", "1", Char('1')),
                Self::key("Errors", "2", Char('2')),
                Self::key("Warnings", "3", Char('3')),
                Self::key("Info", "4", Char('4')),
                Self::key("Debug", "5", Char('5')),
            ],
            _ => vec![Self::key("Inspect", "Enter", Enter)],
        };
        if state.tab == Tab::WorkflowRuns {
            actions.extend([
                Self::key("Replay", "y", Char('y')),
                Self::key("Replay from step", "e", Char('e')),
            ]);
        }
        if matches!(state.tab, Tab::WorkflowRuns | Tab::PipelineRuns) {
            let controllable = if state.tab == Tab::WorkflowRuns {
                state
                    .filtered_runs()
                    .get(state.selected)
                    .is_some_and(|run| State::workflow_control_reason(run).is_none())
            } else {
                state
                    .filtered_pipeline_runs()
                    .get(state.selected)
                    .is_some_and(|run| State::pipeline_control_reason(run).is_none())
            };
            if !controllable {
                actions.retain(|action| !matches!(action.key.code, Char('p' | 'u' | 'x')));
            }
            if state.tab == Tab::WorkflowRuns
                && state
                    .filtered_runs()
                    .get(state.selected)
                    .is_some_and(|run| run.pipeline_run_id.is_some())
            {
                actions.retain(|action| !matches!(action.key.code, Char('y' | 'e')));
            }
        }
        if state.item_count() == 0 {
            actions.retain(|action| {
                matches!(state.tab, Tab::Schedules | Tab::Missions)
                    && action.key.code == KeyCode::Char('n')
                    || matches!(state.tab, Tab::WorkflowRuns | Tab::PipelineRuns)
                        && matches!(action.key.code, KeyCode::Char('f' | 'h' | 'n' | 'b' | 'o'))
            });
        }
        actions.extend([
            Self::key("Search", "/", Char('/')),
            Self::key("Actions", "F4", F(4)),
            Self::key("Refresh", "Ctrl-R", Char('r')),
            Self::key("Help", "F1", F(1)),
        ]);
        if let Some(refresh) = actions.iter_mut().find(|a| a.label == "Refresh") {
            refresh.key.modifiers = KeyModifiers::CONTROL;
        }
        actions
    }

    pub(super) fn palette(state: &State, query: &str) -> Vec<Self> {
        let mut actions = Self::contextual(state);
        actions.retain(|a| a.label != "Actions");
        actions.extend(Tab::ALL.iter().map(|tab| Self {
            label: format!("Go to {}", tab.name()),
            hint: "",
            key: KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            destination: Some(*tab),
        }));
        actions
            .into_iter()
            .filter(|a| matches_query(&a.label, query))
            .collect()
    }
}
