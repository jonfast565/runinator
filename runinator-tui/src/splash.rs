use std::time::{Duration, Instant};

use ratatui::{
    Terminal,
    backend::Backend,
    layout::Alignment,
    style::{Color, Style},
    widgets::Paragraph,
};

const DISPLAY_TIME: Duration = Duration::from_secs(2);
const BANNER: &str = r#" ____  _   _ _   _ ___ _   _    _  _____ ___  ____
|  _ \| | | | \ | |_ _| \ | |  / \|_   _/ _ \|  _ \
| |_) | | | |  \| || ||  \| | / _ \ | || | | | |_) |
|  _ <| |_| | |\  || || |\  |/ ___ \| || |_| |  _ <
|_| \_\\___/|_| \_|___|_| \_/_/   \_\_| \___/|_| \_\
"#;

pub(crate) fn show<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), B::Error> {
    let start = Instant::now();
    while start.elapsed() < DISPLAY_TIME {
        terminal.draw(|frame| {
            let area = frame.area();
            let text = Paragraph::new(BANNER)
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::Cyan));
            frame.render_widget(text, area);
        })?;
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}
