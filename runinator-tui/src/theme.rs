use ratatui::style::{Color, Modifier, Style};

pub(super) const AMBER: Color = Color::Rgb(255, 176, 0);
pub(super) const MUTED: Color = Color::Rgb(135, 145, 156);
pub(super) const PANEL: Color = Color::Rgb(14, 18, 23);

pub(super) fn base() -> Style {
    Style::default().fg(Color::White).bg(Color::Black)
}

pub(super) fn selected() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(AMBER)
        .add_modifier(Modifier::BOLD)
}

pub(super) fn heading() -> Style {
    base().fg(AMBER).add_modifier(Modifier::BOLD)
}

pub(super) fn border(focused: bool) -> Style {
    base().fg(if focused { AMBER } else { Color::DarkGray })
}

pub(super) fn status(value: &str) -> Style {
    base().fg(match value {
        "failed" | "error" | "cancelled" | "rejected" => Color::LightRed,
        "completed" | "succeeded" | "enabled" | "running" | "live" => Color::LightGreen,
        "pending" | "paused" | "waiting" => AMBER,
        _ => Color::Cyan,
    })
}
