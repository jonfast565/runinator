use super::*;

/// The small workflow instruction set. Complex graph constructs lower to these control operations
/// plus typed effects rather than becoming host-side special cases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum WorkflowInstruction {
    /// Mark entry to an author-facing graph node. This is a no-op for evaluation but produces a
    /// stable source-map/journal boundary for cursors, breakpoints, and step-over.
    EnterNode {
        node_id: String,
    },
    Const {
        value: Value,
    },
    LoadLocal {
        name: String,
    },
    StoreLocal {
        name: String,
    },
    Pop,
    Jump {
        target: usize,
    },
    JumpIfFalse {
        target: usize,
    },
    /// Evaluate compiled compute code and push its result. The invocation continuation, when the
    /// program yields, lives in [`WorkflowFrame::Invocation`], never in node-run state.
    Evaluate {
        module: InvocationModule,
    },
    /// Evaluate authoring conditions in declaration order and jump to the first match.
    Branch {
        branches: Vec<WorkflowVmBranch>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<usize>,
    },
    /// A validated high-level selector (switch/toggle/percentage/loop/map/try). Keeping the
    /// selector kind explicit makes lowering exhaustive while the VM owns its deterministic
    /// evaluation semantics.
    Select {
        kind: WorkflowNodeKind,
        configuration: Value,
        targets: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<usize>,
    },
    /// Allocate a durable loop frame from a frozen item collection. `body` is entered for each
    /// item; `exit` is entered after the final item or the iteration limit.
    BeginLoop {
        loop_key: String,
        body: usize,
        exit: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_iterations: Option<u64>,
    },
    /// Advance the loop identified by `loop_key`, recording the stack's top value as the current
    /// item result when present.
    NextLoop {
        loop_key: String,
    },
    /// Guard a graph re-entry point. The visit count is persisted in a re-entry frame, not
    /// inferred from historic node runs.
    Reenter {
        reentry_key: String,
        target: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exhausted: Option<usize>,
        max_visits: u64,
    },
    /// Enter a structured try region. `catch` and `finally` are explicit control-flow targets so
    /// failure does not depend on host-side graph traversal.
    BeginTry {
        try_key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        catch: Option<usize>,
        /// Graph `on_timeout` edge, preferred over `catch` for a timed-out step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on_timeout: Option<usize>,
        /// Graph `on_reject` edge, preferred over `catch` for a rejected step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on_reject: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finally: Option<usize>,
    },
    EndTry {
        try_key: String,
    },
    /// Register an already-successful effect's compensator. The compensator itself is emitted as
    /// a normal effect while [`WorkflowFrame::Compensation`] tracks the unwind.
    RegisterCompensation {
        compensation_key: String,
        request: WorkflowEffectRequest,
    },
    BeginCompensation {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<usize>,
    },
    /// Suspend this continuation until the named effect receives a terminal result.
    Effect {
        request: WorkflowEffectRequest,
    },
    /// Create one continuation per target. Each child has an independent effect sequence.
    Fork {
        targets: Vec<usize>,
        join_key: String,
    },
    /// Park this branch at a join until the host has all expected branch results.
    Join {
        join_key: String,
        /// Number of branch arrivals that belong to this join visit. This is compiled from the
        /// immutable graph rather than inferred from live cursor rows.
        expected: u64,
        #[serde(default)]
        mode: WorkflowBranchPolicy,
    },
    /// Fork a race. The first terminal arrival wins; the persisted race frame records the winner
    /// and makes loser cancellation deterministic after restart.
    Race {
        targets: Vec<usize>,
        race_key: String,
        #[serde(default = "WorkflowBranchPolicy::first_success")]
        winner: WorkflowBranchPolicy,
    },
    /// Start a bounded map. Parent scheduling and each child item's binding are continuation
    /// frames, which permits a map to resume without child-run records.
    BeginMap {
        map_key: String,
        body: usize,
        exit: usize,
        concurrency: u64,
    },
    /// An interrupt safe-point. The host may create a handler continuation from the supplied
    /// target and freeze the interrupted continuation in an interrupt frame.
    CheckInterrupt {
        handlers: Vec<WorkflowVmInterruptHandler>,
    },
    /// Complete an interrupt handler and apply its declared disposition to the frozen branch.
    ResumeInterrupt {
        mode: InterruptMode,
    },
    /// A debugger boundary independent of `EnterNode`; this lets breakpoints target source-map
    /// locations inside a compiled node.
    DebugBoundary {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// Set the workflow's terminal output without ending the current continuation. The artifact
    /// sources are compiled programs so the VM never has to rediscover expressions in node JSON.
    SetOutput {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        event_type: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        artifacts: Vec<WorkflowOutputArtifact>,
    },
    Return,
    Fail {
        message: String,
    },
}
