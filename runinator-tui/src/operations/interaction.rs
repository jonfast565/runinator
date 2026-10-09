use super::*;
use super::{action::Action, interface::NAVIGATION};
use ratatui::layout::{Position, Rect};

impl State {
    pub(super) fn ui_key(&mut self, key: KeyEvent, area: Rect) -> Option<KeyEvent> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(key);
        }
        if let Some(InputMode::Command(query)) = &mut self.input {
            match key.code {
                KeyCode::Esc => self.input = None,
                KeyCode::Up => self.palette_selected = self.palette_selected.saturating_sub(1),
                KeyCode::Down => self.palette_selected += 1,
                KeyCode::Backspace => {
                    query.pop();
                    self.palette_selected = 0;
                }
                KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    query.push(c);
                    self.palette_selected = 0;
                }
                KeyCode::Enter => {
                    let query = query.clone();
                    let action = Action::palette(self, &query)
                        .get(self.palette_selected)
                        .cloned();
                    if let Some(action) = action {
                        self.input = None;
                        if let Some(tab) = action.destination {
                            self.detail = None;
                            self.progress = None;
                            self.switch_tab(tab);
                            self.focus = 1;
                        } else {
                            return self.ui_key(action.key, area);
                        }
                    }
                }
                _ => {}
            }
            if let Some(InputMode::Command(query)) = &self.input {
                self.palette_selected = self
                    .palette_selected
                    .min(Action::palette(self, query).len().saturating_sub(1));
            }
            return None;
        }
        if self.input.is_some() {
            return Some(key);
        }
        if key.code == KeyCode::F(4) || key.code == KeyCode::Char(':') {
            self.palette_selected = 0;
            self.input = Some(InputMode::Command(String::new()));
            return None;
        }
        if key.code == KeyCode::F(1) {
            return Some(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        }
        if self.detail.is_some() || self.progress.is_some() || self.active_adapter.is_some() {
            return Some(key);
        }
        let layout = self.layout(area);
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Left {
                self.switch_tab(self.tab.previous());
                return None;
            }
            if key.code == KeyCode::Right {
                self.switch_tab(self.tab.next());
                return None;
            }
        }
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
            let mut panes = vec![1];
            if layout.sidebar.width > 0 {
                panes.insert(0, 0);
            }
            if layout.preview.width > 0 {
                panes.push(2);
            }
            let index = panes.iter().position(|v| *v == self.focus).unwrap_or(0);
            let next = if key.code == KeyCode::Tab {
                (index + 1) % panes.len()
            } else {
                (index + panes.len() - 1) % panes.len()
            };
            self.focus = panes[next];
            return None;
        }
        if self.focus == 0 && layout.sidebar.width > 0 {
            let tabs: Vec<_> = NAVIGATION.iter().filter_map(|(tab, _)| *tab).collect();
            let index = tabs.iter().position(|tab| *tab == self.tab).unwrap_or(0);
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.switch_tab(tabs[(index + 1) % tabs.len()])
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.switch_tab(tabs[(index + tabs.len() - 1) % tabs.len()])
                }
                KeyCode::Enter | KeyCode::Right => self.focus = 1,
                _ => return Some(key),
            }
            return None;
        }
        if self.focus == 2 && layout.preview.width > 0 {
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.preview_scroll = self.preview_scroll.saturating_add(1)
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.preview_scroll = self.preview_scroll.saturating_sub(1)
                }
                KeyCode::Esc => self.focus = 1,
                _ => return Some(key),
            }
            return None;
        }
        Some(key)
    }

    pub(super) fn mouse_key(&mut self, mouse: event::MouseEvent, area: Rect) -> Option<KeyEvent> {
        use event::{MouseButton, MouseEventKind};
        let point = Position::new(mouse.column, mouse.row);
        let layout = self.layout(area);
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            if let Some((_, action)) = self
                .footer_actions(layout.footer)
                .into_iter()
                .find(|(r, _)| r.contains(point))
            {
                return Some(action.key);
            }
            if self.input.is_some() {
                if let Some(InputMode::Form(form)) = &mut self.input {
                    return form.click(point, layout.content);
                }
                if let Some(InputMode::Command(query)) = &self.input
                    && layout.content.contains(point)
                    && point.y > layout.content.y
                    && point.y < layout.content.bottom().saturating_sub(1)
                {
                    let visible = usize::from(layout.content.height.saturating_sub(2)).max(1);
                    let start = self
                        .palette_selected
                        .saturating_sub(visible.saturating_sub(1));
                    let selected = start + usize::from(point.y - layout.content.y - 1);
                    if selected < Action::palette(self, query).len() {
                        self.palette_selected = selected;
                        return Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                    }
                }
                return None;
            }
            if !self.is_detail() && layout.sidebar.contains(point) && point.y > layout.sidebar.y {
                if let Some((Some(tab), _)) =
                    NAVIGATION.get(usize::from(point.y - layout.sidebar.y - 1))
                {
                    self.switch_tab(*tab);
                    self.focus = 0;
                }
            } else if layout.preview.contains(point) {
                self.focus = 2;
            } else if layout.content.contains(point) && !self.is_detail() {
                self.focus = 1;
                let header = self.table_header_rows();
                if point.y > layout.content.y + header
                    && point.y < layout.content.bottom().saturating_sub(1)
                {
                    let visible =
                        usize::from(layout.content.height.saturating_sub(2 + header)).max(1);
                    let start = self.selected.saturating_sub(visible.saturating_sub(1));
                    self.selected = start + usize::from(point.y - layout.content.y - 1 - header);
                    self.clamp_selection();
                }
            }
        }
        if matches!(
            mouse.kind,
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp
        ) {
            if layout.preview.contains(point) {
                self.focus = 2;
            } else if layout.sidebar.contains(point) && !self.is_detail() {
                self.focus = 0;
            } else if layout.content.contains(point) {
                self.focus = 1;
            } else {
                return None;
            }
            return Some(KeyEvent::new(
                if mouse.kind == MouseEventKind::ScrollDown {
                    KeyCode::Down
                } else {
                    KeyCode::Up
                },
                KeyModifiers::NONE,
            ));
        }
        None
    }
}
