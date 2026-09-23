use crate::theme;
use std::time::{Duration, Instant};

use ratatui::{
    Terminal,
    backend::Backend,
    layout::{Alignment, Constraint, Layout},
    style::Style,
    widgets::Paragraph,
};

const DISPLAY_TIME: Duration = Duration::from_secs(2);
const FRAME_TIME: Duration = Duration::from_millis(90);
const BAR_WIDTH: usize = 24;
const BANNER: &str = r#" ____  _   _ _   _ ___ _   _    _  _____ ___  ____
|  _ \| | | | \ | |_ _| \ | |  / \|_   _/ _ \|  _ \
| |_) | | | |  \| || ||  \| | / _ \ | || | | | |_) |
|  _ <| |_| | |\  || || |\  |/ ___ \| || |_| |  _ <
|_| \_\\___/|_| \_|___|_| \_/_/   \_\_| \___/|_| \_\
"#;

pub(crate) fn show<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), B::Error> {
    let start = Instant::now();
    while start.elapsed() < DISPLAY_TIME {
        terminal.draw(|frame| draw(frame, start.elapsed()))?;
        std::thread::sleep(FRAME_TIME);
    }
    Ok(())
}

pub(crate) fn draw(frame: &mut ratatui::Frame, elapsed: Duration) {
    draw_styled(frame, elapsed, theme::heading());
}

pub(crate) fn draw_styled(frame: &mut ratatui::Frame, elapsed: Duration, style: Style) {
    let progress = (elapsed.as_millis() as usize * BAR_WIDTH / DISPLAY_TIME.as_millis() as usize)
        .min(BAR_WIDTH);

    crate::shell::background(frame);
    let layout = crate::shell::layout(frame.area(), false);
    crate::shell::header(
        frame,
        layout.header,
        "RUNINATOR / STARTUP",
        "Initializing terminal and loading data",
    );
    crate::shell::navigation(
        frame,
        layout.sidebar,
        &[("SESSION", false, true), ("Starting", true, false)],
        false,
    );
    crate::shell::status(frame, layout.status, " Initializing…");
    let area = layout.content;
    let [_, banner_area, status_area, _] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(5),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(area);
    let banner = Paragraph::new(BANNER)
        .alignment(Alignment::Center)
        .style(style.add_modifier(ratatui::style::Modifier::BOLD));
    frame.render_widget(banner, banner_area);

    let bar = format!(
        "STARTING RUNINATOR  [{}{}]",
        "█".repeat(progress),
        "░".repeat(BAR_WIDTH - progress)
    );
    let status = Paragraph::new(bar)
        .alignment(Alignment::Center)
        .style(style);
    frame.render_widget(status, status_area);
}
