use std::time::{Duration, Instant};

use ratatui::{
    Terminal,
    backend::Backend,
    layout::{Alignment, Constraint, Layout},
    style::{Color, Style},
    widgets::{Block, Paragraph},
};

const DISPLAY_TIME: Duration = Duration::from_secs(2);
const FRAME_TIME: Duration = Duration::from_millis(90);
const BAR_WIDTH: usize = 24;
const BANNER: &str = r#" ____  _   _ _   _ _   _ ___ _   _   _  _____ ___  ____
|  _ \| | | | \ | | \ | |_ _| \ | | / \|_   _/ _ \|  _ \
| |_) | | | |  \| |  \| || ||  \| |/ _ \ | || | | | |_) |
|  _ <| |_| | |\  | |\  || || |\  / ___ \| || |_| |  _ <
|_| \_\\___/|_| \_|_| \_|___|_| \_/_/   \_\_| \___/|_| \_\
"#;

pub(crate) fn show<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), B::Error> {
    let start = Instant::now();
    while start.elapsed() < DISPLAY_TIME {
        let progress = (start.elapsed().as_millis() as usize * BAR_WIDTH
            / DISPLAY_TIME.as_millis() as usize)
            .min(BAR_WIDTH);
        terminal.draw(|frame| {
            let area = frame.area();
            frame.render_widget(
                Block::default().style(Style::default().bg(Color::Blue)),
                area,
            );
            let [_, banner_area, status_area, _] = Layout::vertical([
                Constraint::Min(0),
                Constraint::Length(5),
                Constraint::Length(2),
                Constraint::Min(0),
            ])
            .areas(area);
            let banner = Paragraph::new(BANNER).alignment(Alignment::Center).style(
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Blue)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            );
            frame.render_widget(banner, banner_area);

            let bar = format!(
                "STARTING RUNINATOR  [{}{}]",
                "█".repeat(progress),
                "░".repeat(BAR_WIDTH - progress)
            );
            let status = Paragraph::new(bar)
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::White).bg(Color::Blue));
            frame.render_widget(status, status_area);
        })?;
        std::thread::sleep(FRAME_TIME);
    }
    Ok(())
}
