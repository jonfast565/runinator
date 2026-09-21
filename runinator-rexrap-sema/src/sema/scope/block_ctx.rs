/// where a compute-line block sits: a `do` graph node (where `goto` jumps to another node, and
/// is forbidden in an effectful block that dispatches to a worker) or a function body (not a graph
/// region, so `goto` is always rejected).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockCtx {
    ComputeNode { effectful: bool },
    Function,
}
