/// what the operator can do to the lifecycle right now, derived from the shared state in one place
/// so the window can never offer a Stop for a phase with nothing to stop — or strand a slow startup
/// with no way out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// nothing is running: offer Start.
    Startable,
    /// a start is in flight and the action loop is not up yet: offer Cancel startup.
    Starting,
    /// the action loop is up: offer Stop.
    Running,
    /// a stop is draining: offer nothing until it settles.
    Stopping,
}
