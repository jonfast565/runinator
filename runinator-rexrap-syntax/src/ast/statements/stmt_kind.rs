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

impl StmtKind {
    pub fn child_blocks(&self) -> Vec<&Block> {
        match self {
            StmtKind::If(if_stmt) => {
                let mut blocks: Vec<&Block> = if_stmt.arms.iter().map(|(_, body)| body).collect();
                if let Some(else_block) = &if_stmt.else_block {
                    blocks.push(else_block);
                }
                blocks
            }
            StmtKind::For(for_stmt) => vec![&for_stmt.body],
            StmtKind::While(while_stmt) => vec![&while_stmt.body],
            StmtKind::Map(map_stmt) => vec![&map_stmt.body],
            StmtKind::Match(match_stmt) => {
                let mut blocks: Vec<&Block> = match_stmt.arms.iter().map(|arm| &arm.body).collect();
                if let Some(default) = &match_stmt.default {
                    blocks.push(default);
                }
                blocks
            }
            StmtKind::Parallel(parallel) => parallel
                .branches
                .iter()
                .map(|branch| &branch.body)
                .collect(),
            StmtKind::Race(race) => race.branches.iter().collect(),
            StmtKind::Try(try_stmt) => {
                let mut blocks = vec![&try_stmt.body];
                if let Some(catch) = &try_stmt.catch {
                    blocks.push(catch);
                }
                if let Some(finally) = &try_stmt.finally {
                    blocks.push(finally);
                }
                blocks
            }
            StmtKind::Mutex(stmt) => vec![&stmt.body],
            StmtKind::Action(_)
            | StmtKind::TaskCall(_)
            | StmtKind::Compute(_)
            | StmtKind::Subflow(_)
            | StmtKind::Wait(_)
            | StmtKind::Output(_)
            | StmtKind::Yield(_)
            | StmtKind::Input(_)
            | StmtKind::Approval(_)
            | StmtKind::Gate(_)
            | StmtKind::Signal(_)
            | StmtKind::Assert(_)
            | StmtKind::Transform(_)
            | StmtKind::Audit(_)
            | StmtKind::Checkpoint(_)
            | StmtKind::Throttle(_)
            | StmtKind::Cooldown(_)
            | StmtKind::Await(_)
            | StmtKind::Debounce(_)
            | StmtKind::Collect(_)
            | StmtKind::Barrier(_)
            | StmtKind::CircuitBreaker(_)
            | StmtKind::EventSource(_)
            | StmtKind::Config(_)
            | StmtKind::Return(_)
            | StmtKind::Detach(_)
            | StmtKind::Fail(_)
            | StmtKind::Resume(_) => Vec::new(),
        }
    }

    pub fn child_blocks_mut(&mut self) -> Vec<&mut Block> {
        match self {
            StmtKind::If(stmt) => {
                let mut blocks: Vec<&mut Block> =
                    stmt.arms.iter_mut().map(|(_, body)| body).collect();
                blocks.extend(stmt.else_block.as_mut());
                blocks
            }
            StmtKind::For(stmt) => vec![&mut stmt.body],
            StmtKind::While(stmt) => vec![&mut stmt.body],
            StmtKind::Map(stmt) => vec![&mut stmt.body],
            StmtKind::Try(stmt) => {
                let mut blocks: Vec<&mut Block> = vec![&mut stmt.body];
                blocks.extend(stmt.catch.as_mut());
                blocks.extend(stmt.finally.as_mut());
                blocks
            }
            StmtKind::Match(stmt) => {
                let mut blocks: Vec<&mut Block> =
                    stmt.arms.iter_mut().map(|arm| &mut arm.body).collect();
                blocks.extend(stmt.default.as_mut());
                blocks
            }
            StmtKind::Parallel(stmt) => stmt.branches.iter_mut().map(|b| &mut b.body).collect(),
            StmtKind::Race(stmt) => stmt.branches.iter_mut().collect(),
            StmtKind::Mutex(stmt) => vec![&mut stmt.body],
            StmtKind::Action(_)
            | StmtKind::TaskCall(_)
            | StmtKind::Compute(_)
            | StmtKind::Subflow(_)
            | StmtKind::Wait(_)
            | StmtKind::Output(_)
            | StmtKind::Yield(_)
            | StmtKind::Input(_)
            | StmtKind::Approval(_)
            | StmtKind::Gate(_)
            | StmtKind::Signal(_)
            | StmtKind::Assert(_)
            | StmtKind::Transform(_)
            | StmtKind::Audit(_)
            | StmtKind::Checkpoint(_)
            | StmtKind::Throttle(_)
            | StmtKind::Cooldown(_)
            | StmtKind::Await(_)
            | StmtKind::Debounce(_)
            | StmtKind::Collect(_)
            | StmtKind::Barrier(_)
            | StmtKind::CircuitBreaker(_)
            | StmtKind::EventSource(_)
            | StmtKind::Config(_)
            | StmtKind::Return(_)
            | StmtKind::Detach(_)
            | StmtKind::Fail(_)
            | StmtKind::Resume(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod stmt_kind_tests;
