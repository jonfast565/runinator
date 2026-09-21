use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Action(ActionStmt),
    /// a call to a `task fn`, inlined at this site during lowering.
    TaskCall(TaskCallStmt),
    Compute(ComputeStmt),
    Subflow(SubflowStmt),
    Wait(WaitStmt),
    Output(OutputStmt),
    Yield(Expr),
    Input(InputStmt),
    Approval(ApprovalStmt),
    Gate(GateStmt),
    Signal(SignalStmt),
    Assert(AssertStmt),
    Transform(TransformStmt),
    Audit(AuditStmt),
    Checkpoint(CheckpointStmt),
    Mutex(MutexStmt),
    Throttle(ThrottleStmt),
    Cooldown(CooldownStmt),
    Await(AwaitStmt),
    Debounce(DebounceStmt),
    Collect(CollectStmt),
    Barrier(BarrierStmt),
    CircuitBreaker(CircuitBreakerStmt),
    EventSource(EventSourceStmt),
    Config(ConfigStmt),
    /// `return <expr>?` — supplies the run's result and continues to the generated `end` node.
    Return(Option<Expr>),
    /// `detach <handle>` — stop tracking an `async` task handle; it is never joined.
    Detach(String),
    Fail(Option<Expr>),
    If(IfStmt),
    For(ForStmt),
    While(WhileStmt),
    Match(MatchStmt),
    Parallel(ParallelStmt),
    Try(TryStmt),
    /// `resume`, `resume next`, `resume restart`, `resume fail` — ends an interrupt handler region.
    Resume(ResumeStmt),
    Race(RaceStmt),
    Map(MapStmt),
}
