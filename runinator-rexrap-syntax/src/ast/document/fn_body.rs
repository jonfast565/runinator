use super::*;

/// a function body: a single expression (`= expr`) or a compute-style block of statements
/// (`= { let …; … ; return e }`). block bodies reuse the compute-line grammar and lower to the same
/// `$let`/`$return`/`$if` program form a `do` block produces.
#[derive(Debug, Clone, PartialEq)]
pub enum FnBody {
    Expr(Box<Expr>),
    Block(Vec<ComputeLine>),
    /// a `task fn` body: `do { … }`, a region of runtime statements inlined at each call site.
    Run(Block),
}
