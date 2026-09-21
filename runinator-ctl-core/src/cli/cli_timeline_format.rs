use super::*;

/// Presentation used by workflow and pipeline execution timelines.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum CliTimelineFormat {
    /// Chronological terminal table.
    #[default]
    Table,
    /// Compact ASCII execution graph.
    Graph,
    /// Complete machine-readable execution record.
    Json,
}
