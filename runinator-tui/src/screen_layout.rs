use ratatui::layout::{Constraint, Layout, Rect};

pub(crate) struct ScreenLayout {
    pub header: Rect,
    pub sidebar: Rect,
    pub content: Rect,
    pub preview: Rect,
    pub status: Rect,
    pub footer: Rect,
}

impl ScreenLayout {
    pub fn new(area: Rect, detail: bool) -> Self {
        let [header, body, status, footer] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        let sidebar_width = if area.width >= 80 && area.height >= 24 {
            18
        } else {
            0
        };
        let preview_width = if area.width >= 120 && area.height >= 24 && !detail {
            36
        } else {
            0
        };
        let [sidebar, content, preview] = Layout::horizontal([
            Constraint::Length(sidebar_width),
            Constraint::Min(1),
            Constraint::Length(preview_width),
        ])
        .areas(body);
        Self {
            header,
            sidebar,
            content,
            preview,
            status,
            footer,
        }
    }
}
