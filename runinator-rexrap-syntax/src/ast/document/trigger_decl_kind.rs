use super::*;

/// the kind-specific payload of a header trigger declaration.
#[derive(Debug, Clone, PartialEq)]
pub enum TriggerDeclKind {
    /// `trigger cron <schedule>`: `schedule` is a string expression (the cron expression), with an
    /// optional blackout window and catch-up policy.
    Cron {
        schedule: Expr,
        blackout_start: Option<Expr>,
        blackout_end: Option<Expr>,
        catchup: Option<CatchupDecl>,
    },
    /// `trigger schedule { ... }`: a portable `ScheduleSpec` object, with zero or more recurring
    /// schedule objects excluding occurrences.
    Schedule {
        schedule: Expr,
        exclusions: Vec<Expr>,
        catchup: Option<CatchupDecl>,
    },
    /// `trigger on_<event> workflow <target>`: start `target` when this workflow run reaches the
    /// matching terminal state.
    Chained { event: ChainEvent, target: Expr },
}
