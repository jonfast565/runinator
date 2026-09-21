#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardAction {
    Continue,
    CloseMonitor,
    StopSupervisor,
}
