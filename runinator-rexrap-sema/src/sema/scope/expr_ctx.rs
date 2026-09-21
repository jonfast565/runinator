/// where an expression sits: a declarative position is evaluated eagerly by the reducer (so it may
/// only call pure intrinsics), while a compute position runs in `std.run`/`std.exec` and may call
/// effectful intrinsics. purity — not the grammar — decides which calls are legal where.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExprCtx {
    Declarative,
    Compute,
}
