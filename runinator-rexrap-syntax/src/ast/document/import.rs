#[allow(unused_imports)]
use super::*;

/// a header `import [kind] <path> [@revision(N|latest)] (as <alias>)?` declaration. `path` is the
/// dotted namespace (`std.strings`, `acme.billing.reconcile`); `alias` binds a short local name.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub kind: Option<ImportKind>,
    pub path: String,
    /// `@revision(N)` pins one revision; `@revision(latest)` pins whichever is newest when the
    /// pack is applied. Either is resolved to an immutable binding at apply time, never treated
    /// as a runtime name lookup.
    pub revision: Option<RevisionSelector>,
    pub alias: Option<String>,
    pub span: Span,
    pub comments: CommentSet,
}
