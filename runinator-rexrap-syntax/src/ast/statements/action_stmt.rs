#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct ActionStmt {
    pub provider: String,
    pub function: String,
    /// argument entries in source order. a `...alias` spread is carried as an entry whose value
    /// is `ExprKind::Spread`; desugaring expands it in place before sema and lowering.
    pub args: Vec<(String, Expr)>,
    pub modifiers: Modifiers,
}

impl ActionStmt {
    /// A sole workflow-input spread passes the object without manufacturing absent fields.
    pub fn spreads_input(&self) -> bool {
        matches!(self.args.as_slice(), [(_, Expr {kind: ExprKind::Spread(name), ..})] if name == "params")
    }
}
