/// The durable lifecycle assigned to every application table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableDataPolicy {
    /// Rows are copied to compressed cold storage before deletion.
    ColdArchive,
    /// Rows are deleted by a foreign-key cascade with a parent that has its own policy.
    CascadeWithParent,
    /// A bounded service loop or reference-aware garbage collector prunes the table.
    ServiceRetention,
    /// The table is bounded mutable state rather than append-only history.
    BoundedState,
    /// Operators or resource APIs own creation and explicit deletion.
    ExplicitLifecycle,
}
