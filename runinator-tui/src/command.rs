use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// One enabled command, shared by the action strip, mouse dispatch and palettes.
#[derive(Clone)]
pub(crate) struct Command<T = ()> {
    pub label: String,
    pub hint: &'static str,
    pub key: KeyEvent,
    pub destination: Option<T>,
}

impl<T> Command<T> {
    pub(crate) fn key(label: &str, hint: &'static str, key: KeyCode) -> Self {
        Self {
            label: label.into(),
            hint,
            key: KeyEvent::new(key, KeyModifiers::NONE),
            destination: None,
        }
    }
    pub(crate) fn control(mut self) -> Self {
        self.key.modifiers = KeyModifiers::CONTROL;
        self
    }
}

pub(crate) fn monitor_commands(stop: bool) -> Vec<Command> {
    vec![
        Command::key("Focus", "Tab", KeyCode::Tab),
        Command::key("Prev", "Ctrl-Left", KeyCode::Left).control(),
        Command::key("Next", "Ctrl-Right", KeyCode::Right).control(),
        Command::key(if stop { "Stop" } else { "Exit" }, "q", KeyCode::Char('q')),
    ]
}
