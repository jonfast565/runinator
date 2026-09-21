use super::*;

pub(super) enum HigherOrderDrive {
    Call,
    Complete(Value),
}
