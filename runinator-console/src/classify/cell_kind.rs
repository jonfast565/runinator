/// what a cell turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellKind {
    /// a single expression, evaluable in process against the session's bindings.
    Expression,
    /// a `compute { ... }` program, still evaluable in process.
    Do,
    /// function declarations with no executable body. Successful execution publishes them to the
    /// session library and deliberately creates no value binding.
    Library,
    /// anything effectful or structural becomes a scratch workflow and goes through the reducer.
    Workflow,
}
