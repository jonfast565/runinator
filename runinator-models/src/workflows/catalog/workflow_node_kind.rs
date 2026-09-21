use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowNodeKind {
    Start,
    Action,
    Wait,
    Condition,
    Switch,
    /// route to `on` or `off` based on the truthiness of a single value (a literal light switch).
    Toggle,
    /// route to one of several weighted buckets by a stable hash of a key (percentage rollouts).
    Percentage,
    Approval,
    Gate,
    Signal,
    Loop,
    Parallel,
    Join,
    Try,
    Map,
    Race,
    Output,
    Input,
    Subflow,
    Config,
    End,
    Fail,
    // --- new node kinds (easiest → most complex) ---
    /// evaluate named boolean assertions; fails with a structured violation list.
    Assert,
    /// resolve named expression bindings into the run context; no side effects.
    Transform,
    /// append a tamper-evident audit record to the workflow audit log.
    Audit,
    /// snapshot run state at a named point; enables rollback via the control-plane API.
    Checkpoint,
    /// acquire a named distributed mutex; parks until the lock is available.
    Mutex,
    /// enforce a cross-run rate limit; parks until a token is available.
    Throttle,
    /// named cross-run cooldown: a pass within the window short-circuits the run to success
    /// without running the body, so at most one pass proceeds per window.
    Cooldown,
    /// wait for one or more independently-started workflow runs to reach a terminal state.
    AwaitRun,
    /// park for a trailing delay that resets when re-triggered; collapses event bursts.
    Debounce,
    /// accumulate externally-delivered items until a count or time threshold is met.
    Collect,
    /// park until N runs reach this named barrier; the last arrival releases all waiters.
    Barrier,
    /// track failure rates across runs; fast-fail or route to fallback when tripped.
    CircuitBreaker,
    /// subscribe to a named event stream; drives a body subgraph on each matching event.
    EventSource,
    /// terminates an interrupt handler region and hands control back to the thread the interrupt
    /// suspended, choosing how that thread proceeds. legal only inside a handler region.
    Resume,
    /// run a compiled invocation program, suspending on each durable call it makes.
    ///
    /// one invocation frame spans every call the program yields on, keeping retries, logs, and
    /// artifacts attributed to the authored node.
    Invocation,
    /// begins an interrupt handler region. workflow metadata links a source to this entry.
    ///
    /// the interrupt analogue of [`WorkflowNodeKind::Start`]: a workflow has one primary entry
    /// point and one of these per declared handler. the runtime places a cursor here when it
    /// raises the interrupt; nothing may transition into it.
    Interrupt,
}

impl WorkflowNodeKind {
    /// every node kind in a stable, UI-facing order. used to build the metadata catalog; the
    /// catalog's per-kind `match` is what guarantees exhaustiveness at compile time.
    pub const ALL: [WorkflowNodeKind; 38] = [
        WorkflowNodeKind::Start,
        WorkflowNodeKind::Action,
        WorkflowNodeKind::Wait,
        WorkflowNodeKind::Condition,
        WorkflowNodeKind::Switch,
        WorkflowNodeKind::Toggle,
        WorkflowNodeKind::Percentage,
        WorkflowNodeKind::Approval,
        WorkflowNodeKind::Gate,
        WorkflowNodeKind::Signal,
        WorkflowNodeKind::Loop,
        WorkflowNodeKind::Parallel,
        WorkflowNodeKind::Join,
        WorkflowNodeKind::Try,
        WorkflowNodeKind::Map,
        WorkflowNodeKind::Race,
        WorkflowNodeKind::Output,
        WorkflowNodeKind::Input,
        WorkflowNodeKind::Subflow,
        WorkflowNodeKind::Config,
        WorkflowNodeKind::Assert,
        WorkflowNodeKind::Transform,
        WorkflowNodeKind::Audit,
        WorkflowNodeKind::Checkpoint,
        WorkflowNodeKind::Mutex,
        WorkflowNodeKind::Throttle,
        WorkflowNodeKind::Cooldown,
        WorkflowNodeKind::AwaitRun,
        WorkflowNodeKind::Debounce,
        WorkflowNodeKind::Collect,
        WorkflowNodeKind::Barrier,
        WorkflowNodeKind::CircuitBreaker,
        WorkflowNodeKind::EventSource,
        WorkflowNodeKind::Invocation,
        WorkflowNodeKind::End,
        WorkflowNodeKind::Fail,
        WorkflowNodeKind::Interrupt,
        WorkflowNodeKind::Resume,
    ];
}
