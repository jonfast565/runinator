/// Why a bounded poll could not safely reach its end.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PollLimit {
    /// The source handed back a cursor it had already issued, so following it would loop.
    ///
    /// This compares cursor *values*, so it catches an opaque cursor that repeats and nothing
    /// else. A page-number cursor increments on every page by construction and can never repeat,
    /// so a source that ignores the page parameter and returns the same body forever is not caught
    /// here — it walks the full budget and surfaces as [`PollLimit::PageBudget`], a hard error.
    /// A caller paging by number owes its own check that the request it builds honours the
    /// parameter; see `GitHubOperation::paginates`.
    RepeatedCursor,
    /// The walk reached `max_pages` with the source still offering more.
    PageBudget { max_pages: usize },
}
