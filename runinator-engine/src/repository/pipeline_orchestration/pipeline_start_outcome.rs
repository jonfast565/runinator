#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineStartOutcome {
    Started,
    Queued,
    Skipped,
}
