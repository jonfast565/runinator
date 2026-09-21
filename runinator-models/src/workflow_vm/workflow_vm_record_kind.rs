/// The record whose version a compatibility check rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowVmRecordKind {
    Module,
    Continuation,
    SourceMap,
    Effect,
    Journal,
}

impl std::fmt::Display for WorkflowVmRecordKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Module => "module",
            Self::Continuation => "continuation",
            Self::SourceMap => "source map",
            Self::Effect => "effect",
            Self::Journal => "journal record",
        })
    }
}
