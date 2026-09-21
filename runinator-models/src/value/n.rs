#[derive(Debug, Clone, PartialEq)]
pub(super) enum N {
    PosInt(u64),
    NegInt(i64),
    Float(f64),
}
