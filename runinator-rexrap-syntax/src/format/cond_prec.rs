#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CondPrec {
    Lowest,
    Or,
    And,
    Unary,
    Primary,
}
