#[allow(unused_imports)]
use super::*;

/// A node-owned basic block.  The block boundary is also the unit recorded in the module's
/// source map, so every instruction generated for a graph node has one stable graph location.

pub(super) struct BasicBlock {
    pub(super) label: Label,
    pub(super) node_id: String,
    pub(super) instructions: Vec<PendingInstruction>,
    /// Whether an interrupt may suspend a thread positioned here.
    pub(super) interruptible: bool,
    /// Offset within the block of its trailing exit sequence, when it has one.
    pub(super) exit_offset: Option<usize>,
}
