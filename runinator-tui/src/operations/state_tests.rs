use super::*;
use ratatui::{Terminal, backend::TestBackend};

fn state() -> State {
    let server = "http://127.0.0.1:8080".to_string();
    let client = Client::with_credentials(StaticLocator::new(server.clone()), None)
        .expect("test API client");
    State::new(client, server, None, None)
}

#[test]
fn system_view_scrolls_and_renders_on_a_short_terminal() {
    let mut state = state();
    state.tab = 7;
    assert!(state.item_count() >= 2);
    state.selected = 1;
    let mut terminal = Terminal::new(TestBackend::new(50, 16)).expect("test terminal");
    terminal
        .draw(|frame| state.draw(frame))
        .expect("system page renders");
    let buffer = terminal.backend().buffer();
    let screen = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(screen.contains("System"));
    assert!(screen.contains("Runinator (Unknown) - Operations"));
}

#[test]
fn help_overlay_has_keyboard_and_inspection_guidance() {
    let mut state = state();
    state.show_help();
    let (_, lines) = state.detail.as_ref().expect("help overlay");
    assert!(lines.iter().any(|line| line.contains("Shift-Tab")));
    assert!(lines.iter().any(|line| line.contains("Enter: inspect")));
}
