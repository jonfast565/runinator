use super::RuntimePage;
use super::{DashboardSnapshot, runtime_action::RuntimeAction};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Copy)]
pub(super) struct RuntimeView {
    pub(super) nav_focus: bool,
    pub(super) page: RuntimePage,
    pub(super) component_page: usize,
    pub(super) selected_component: usize,
    pub(super) log_scroll: usize,
    pub(super) detail_scroll: u16,
}

impl RuntimeView {
    pub(super) fn switch_page(&mut self, page: RuntimePage) {
        if self.page != page {
            self.page = page;
            self.detail_scroll = 0;
        }
    }

    pub(super) fn handle_key(
        &mut self,
        key: KeyEvent,
        snapshot: &DashboardSnapshot,
        page_count: usize,
    ) -> RuntimeAction {
        let has_profiles = snapshot
            .components
            .iter()
            .any(|component| component.name == "execution profiles");
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return RuntimeAction::Shutdown;
        }
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab | KeyCode::F(4)) {
            self.nav_focus = !self.nav_focus;
            return RuntimeAction::Continue;
        }
        if self.nav_focus {
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.switch_page(self.page.next(has_profiles))
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.switch_page(self.page.previous(has_profiles))
                }
                KeyCode::Enter | KeyCode::Esc => self.nav_focus = false,
                KeyCode::Left | KeyCode::Right | KeyCode::Char('q') => {}
                _ => return RuntimeAction::Continue,
            }
            if !matches!(
                key.code,
                KeyCode::Left | KeyCode::Right | KeyCode::Char('q')
            ) {
                return RuntimeAction::Continue;
            }
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return RuntimeAction::Shutdown,
            KeyCode::Right => self.switch_page(self.page.next(has_profiles)),
            KeyCode::Left => self.switch_page(self.page.previous(has_profiles)),
            KeyCode::Up | KeyCode::Char('k') => match self.page {
                RuntimePage::Overview => {
                    self.component_page = self.component_page.saturating_sub(1)
                }
                RuntimePage::Components => {
                    self.selected_component = self.selected_component.saturating_sub(1);
                    self.detail_scroll = 0;
                }
                RuntimePage::Logs => {
                    self.log_scroll = self
                        .log_scroll
                        .saturating_add(1)
                        .min(snapshot.logs.len().saturating_sub(1))
                }
                RuntimePage::Profiles => self.detail_scroll = self.detail_scroll.saturating_sub(1),
                _ => {}
            },
            KeyCode::Down | KeyCode::Char('j') => match self.page {
                RuntimePage::Overview => {
                    self.component_page =
                        (self.component_page + 1).min(page_count.saturating_sub(1))
                }
                RuntimePage::Components => {
                    self.selected_component = (self.selected_component + 1)
                        .min(snapshot.components.len().saturating_sub(1));
                    self.detail_scroll = 0;
                }
                RuntimePage::Logs => self.log_scroll = self.log_scroll.saturating_sub(1),
                RuntimePage::Profiles => self.detail_scroll = self.detail_scroll.saturating_add(1),
                _ => {}
            },
            KeyCode::Char('f') if self.page == RuntimePage::Logs => self.log_scroll = 0,
            KeyCode::PageUp
                if matches!(self.page, RuntimePage::Components | RuntimePage::Profiles) =>
            {
                self.detail_scroll = self.detail_scroll.saturating_sub(5)
            }
            KeyCode::PageDown
                if matches!(self.page, RuntimePage::Components | RuntimePage::Profiles) =>
            {
                self.detail_scroll = self.detail_scroll.saturating_add(5)
            }
            KeyCode::Char(character)
                if self.page == RuntimePage::Profiles
                    && !key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                return RuntimeAction::HostKey(character);
            }
            _ => {}
        }
        RuntimeAction::Continue
    }
}

#[cfg(test)]
#[path = "runtime_view_tests.rs"]
mod tests;
