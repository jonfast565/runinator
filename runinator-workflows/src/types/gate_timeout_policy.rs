#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateTimeoutPolicy {
    Fail,
    Continue,
}
