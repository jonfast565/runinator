use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum CondKind {
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Not(Box<Cond>),
    Expr(Expr),
    Cmp { left: Expr, op: CmpOp, right: Expr },
    Exists(Expr),
}
