#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ProgressKind {
    Workflow,
    Pipeline,
}
