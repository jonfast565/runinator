use super::DashboardMode;

pub(super) struct SupervisorView {
    pub selected: usize,
    pub mode: DashboardMode,
    pub process_page_rows: usize,
    pub page: usize,
    pub nav_focus: bool,
}
