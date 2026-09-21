#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ExprPrec {
    Lowest,
    // a ternary binds loosest of the operators (just above a lambda).
    Ternary,
    // a relational comparison binds looser than every value operator.
    Compare,
    // compute arithmetic tiers, looser than coalesce/concat (which sit inside `cprimary`).
    Sum,
    Product,
    Unary,
    Coalesce,
    Concat,
    Primary,
}
