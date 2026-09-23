use super::RuntimePage;

pub(super) struct RuntimeView {
    pub(super) nav_focus: bool,
    pub(super) page: RuntimePage,
    pub(super) component_page: usize,
    pub(super) selected_component: usize,
    pub(super) log_scroll: usize,
    pub(super) detail_scroll: u16,
}
