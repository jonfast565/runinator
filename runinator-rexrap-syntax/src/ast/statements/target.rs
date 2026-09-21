/// a transition destination. `done` and `fail` are reserved labels that resolve to the
/// synthetic terminal nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Label(String),
    /// the generated successful terminal, spelled `end` in source.
    End,
    /// the generated failing terminal, spelled `fail` in source.
    Fail,
}
