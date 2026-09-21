use super::*;

pub(super) enum FrameExit {
    Completed(Value),
    Returned,
}
