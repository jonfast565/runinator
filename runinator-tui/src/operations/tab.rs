#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Tab {
    Overview,
    Components,
    Workflows,
    Pipelines,
    WorkflowRuns,
    PipelineRuns,
    Missions,
    Attention,
    Schedules,
    Ingress,
    Diagnostics,
    Logs,
    System,
}

impl Tab {
    pub(super) const ALL: [Self; 13] = [
        Self::Overview,
        Self::Components,
        Self::Workflows,
        Self::Pipelines,
        Self::WorkflowRuns,
        Self::PipelineRuns,
        Self::Missions,
        Self::Attention,
        Self::Schedules,
        Self::Ingress,
        Self::Diagnostics,
        Self::Logs,
        Self::System,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Components => "Components",
            Self::Workflows => "Workflows",
            Self::Pipelines => "Pipelines",
            Self::WorkflowRuns => "Workflow Runs",
            Self::PipelineRuns => "Pipeline Runs",
            Self::Missions => "Missions",
            Self::Attention => "Attention",
            Self::Schedules => "Schedules",
            Self::Ingress => "Ingress",
            Self::Diagnostics => "Diagnostics",
            Self::Logs => "Logs",
            Self::System => "System",
        }
    }

    pub(super) fn index(self) -> usize {
        Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }

    pub(super) fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub(super) fn previous(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}
