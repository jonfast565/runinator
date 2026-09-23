use crate::{screen_layout::ScreenLayout, theme};
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
};

pub(crate) fn background(frame: &mut Frame) {
    frame.render_widget(Block::default().style(theme::base()), frame.area());
}

pub(crate) fn header(frame: &mut Frame, area: Rect, title: &str, subtitle: &str) {
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(format!(" {title}"), theme::selected()),
            Line::styled(format!(" {subtitle}"), theme::base().fg(theme::MUTED)),
        ]),
        area,
    );
}

pub(crate) fn navigation(
    frame: &mut Frame,
    area: Rect,
    items: &[(&str, bool, bool)],
    focused: bool,
) {
    if area.width == 0 {
        return;
    }
    let items = items
        .iter()
        .map(|(name, active, heading)| {
            ListItem::new(format!(" {name}")).style(if *active {
                theme::selected()
            } else if *heading {
                theme::heading()
            } else {
                theme::base().fg(theme::MUTED)
            })
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border(focused))
                .title(" FUNCTIONS "),
        ),
        area,
    );
}

pub(crate) fn status(frame: &mut Frame, area: Rect, text: &str) {
    frame.render_widget(Paragraph::new(text).style(theme::heading()), area);
}

pub(crate) fn action(frame: &mut Frame, area: Rect, key: &str, label: &str) {
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" {key} "), theme::selected()),
            Span::styled(format!("{label} "), theme::base().fg(theme::AMBER)),
        ])),
        area,
    );
}

pub(crate) fn action_areas(area: Rect, actions: &[(&str, &str)]) -> Vec<Rect> {
    let mut x = area.x;
    actions
        .iter()
        .map(|(key, label)| {
            let width = (key.len() + label.len() + 3) as u16;
            if x.saturating_add(width) > area.right() {
                return Rect::default();
            }
            let rect = Rect::new(x, area.y, width, area.height);
            x += width + 1;
            rect
        })
        .collect()
}

pub(crate) fn layout(area: Rect, preview: bool) -> ScreenLayout {
    ScreenLayout::new(area, !preview)
}

pub(crate) fn command_areas<T>(area: Rect, commands: &[crate::command::Command<T>]) -> Vec<Rect> {
    action_areas(
        area,
        &commands
            .iter()
            .map(|c| (c.hint, c.label.as_str()))
            .collect::<Vec<_>>(),
    )
}

pub(crate) fn commands<T>(frame: &mut Frame, area: Rect, commands: &[crate::command::Command<T>]) {
    for (rect, command) in command_areas(area, commands).into_iter().zip(commands) {
        action(frame, rect, command.hint, &command.label);
    }
}

pub(crate) fn command_at<T>(
    area: Rect,
    commands: &[crate::command::Command<T>],
    point: ratatui::layout::Position,
) -> Option<ratatui::crossterm::event::KeyEvent> {
    command_areas(area, commands)
        .iter()
        .position(|r| r.contains(point))
        .map(|i| commands[i].key)
}
