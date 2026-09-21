/// What leaving the dashboard means depends on who owns the supervision loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardMode {
    /// `status --watch`: closing only detaches this reader.
    Monitor,
    /// `start --foreground`: closing asks the foreground supervisor to stop gracefully.
    ForegroundSupervisor,
}
