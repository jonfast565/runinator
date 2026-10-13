/// A PID plus start identity prevents cleanup from signaling a subsequently reused process ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProcessIdentity {
    pub pid: u32,
    pub parent: u32,
    pub started: String,
}
