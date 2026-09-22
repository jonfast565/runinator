#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ProgressMode {
    Graph,
    Gantt,
    Summary,
    Json,
    Help,
}

impl ProgressMode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Graph => "Graph",
            Self::Gantt => "Gantt",
            Self::Summary => "Summary",
            Self::Json => "JSON",
            Self::Help => "Help",
        }
    }
}
