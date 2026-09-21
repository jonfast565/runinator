use super::*;

/// one entry in a script's result list. a step either returned rows or affected them.
#[cfg_attr(
    not(any(feature = "postgres", feature = "mariadb", feature = "sqlite")),
    allow(dead_code)
)]
#[derive(Clone, Debug)]
pub enum StepOutcome {
    Rows(RowSet),
    Affected(ExecOutcome),
}
