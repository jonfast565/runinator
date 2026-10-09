//! Drawing the console.
//!
//! Uses the common terminal shell. The content region contains the scrollable transcript,
//! input and completion menu. Drawing and hit testing use the same band geometry.

use crate::{shell, theme};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use super::transcript::Window;

/// how many rows the input band may grow to before it scrolls internally.
const MAX_INPUT_ROWS: u16 = 4;

/// how many rows the completion menu may take.
const MAX_MENU_ROWS: u16 = 3;

/// how many candidates the menu puts on one row.
const MENU_COLUMNS: usize = 6;

/// the two halves of the console that scroll independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pane {
    Output,
    Input,
}

/// everything the console draws, gathered by the caller so drawing stays a pure function of it.

/// where the bands fall for an area, an input buffer, and a menu of `candidates` entries.
pub(crate) fn bands(area: Rect, buffer: &str, candidates: usize, footer: bool) -> Bands {
    let layout = shell::layout(area, false);
    let [output, input, menu] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(input_rows(buffer)),
        Constraint::Length(menu_rows(candidates, footer)),
    ])
    .areas(layout.content);
    Bands {
        header: layout.header,
        sidebar: layout.sidebar,
        status: layout.status,
        output,
        input,
        menu,
        legend: layout.footer,
    }
}

pub(crate) fn draw(frame: &mut Frame, view: &PromptView) -> Bands {
    let bands = bands(
        frame.area(),
        view.buffer,
        view.menu.len(),
        view.note.is_some() || view.hint.is_some(),
    );

    shell::background(frame);
    shell::header(
        frame,
        bands.header,
        &view.title.to_uppercase(),
        &format!("{} · {}", view.session, view.api_base_url),
    );
    shell::navigation(
        frame,
        bands.sidebar,
        &[
            ("SESSION", false, true),
            ("Command", view.page == 0, false),
            ("Transcript", view.page == 1, false),
            ("Help", view.page == 2, false),
        ],
        view.page != 0,
    );
    frame.render_widget(status_bar(view), bands.status);
    if view.page == 2 {
        frame.render_widget(Paragraph::new("CONSOLE COMMANDS\n\nEnter      Run command / expression\nTab        Complete\nUp/Down    Input history\nPgUp/PgDn  Scroll transcript\nShift+End  Follow output\nF4         Next pane\nF1 / Esc   Help / return\nCtrl+D     Exit when input is empty\nCtrl+C     Cancel running command\n\nUse :help for available session commands.").style(theme::base()), bands.output);
    } else {
        frame.render_widget(output_pane(view), bands.output);
    }
    frame.render_widget(input_box(view, bands.input), bands.input);
    frame.render_widget(menu_list(view), bands.menu);
    shell::commands(frame, bands.legend, &commands(view.state, view.page));
    if view.page == 0 && view.state == "ready" && bands.input.height > 1 {
        place_caret(frame, view, bands.input);
    }
    bands
}

// the session on the left, what the console is doing on the right, the service in between.
fn status_bar<'a>(view: &'a PromptView<'a>) -> Paragraph<'a> {
    let state = if view.state == "ready" {
        if view.connection_verified {
            "connected"
        } else {
            "unverified"
        }
    } else {
        view.state
    };
    Paragraph::new(format!(
        " {state} · {} · PgUp/PgDn scroll · F4 switch pane",
        view.session
    ))
    .style(theme::heading())
}

// the retained command output. it does not wrap: the console prints tables, and a wrapped table is
// unreadable in a way a truncated one is not — the pane scrolls sideways instead.
fn output_pane<'a>(view: &'a PromptView<'a>) -> Paragraph<'a> {
    let window = view.output;
    let lines: Vec<Line> = window.lines.iter().map(|line| Line::raw(*line)).collect();
    Paragraph::new(lines)
        .scroll((0, window.column as u16))
        .block(
            Block::new()
                .borders(Borders::TOP)
                .border_style(theme::base().fg(theme::MUTED))
                .title(position_title(window)),
        )
}

// what the pane is showing, and — when it has been scrolled back — a marker saying so, since a
// stale pane that looks live is the one way this can mislead.
fn position_title<'a>(window: &Window<'a>) -> Line<'a> {
    if window.total == 0 {
        return Line::styled(" output ", theme::base().fg(theme::MUTED));
    }
    let last = window.first + window.lines.len().saturating_sub(1);
    let mut spans = vec![Span::styled(
        format!(" output {}-{}/{} ", window.first, last, window.total),
        theme::base().fg(theme::MUTED),
    )];
    if window.dropped > 0 {
        spans.push(Span::styled(
            format!("({} dropped) ", window.dropped),
            theme::base().fg(theme::MUTED),
        ));
    }
    if !window.following {
        spans.push(Span::styled(
            "↑ scrolled · Shift+End follows ",
            theme::heading(),
        ));
    }
    Line::from(spans)
}

// the buffer, with a sigil that says which language the line is in and a continuation marker on
// every line after the first.
fn input_box<'a>(view: &'a PromptView<'a>, area: Rect) -> Paragraph<'a> {
    let command = view.buffer.trim_start().starts_with(':');
    let sigil = if command { ":" } else { "›" };
    let lines: Vec<Line> = view
        .buffer
        .split('\n')
        .enumerate()
        .map(|(index, text)| {
            let marker = if index == 0 { sigil } else { "·" };
            Line::from(vec![
                Span::styled(
                    format!("{marker} "),
                    if command {
                        theme::heading()
                    } else {
                        Style::new().green()
                    },
                ),
                Span::raw(text),
            ])
        })
        .collect();

    Paragraph::new(lines)
        .scroll((
            input_scroll(view, area.height),
            input_column(view, area.width),
        ))
        // the style goes on the border alone: a block style would tint the buffer itself, and the
        // line being typed should read as ordinary terminal text.
        .block(
            Block::new()
                .borders(Borders::TOP)
                .border_style(theme::base().fg(theme::MUTED)),
        )
}

// the completion candidates, the hint for the value being typed, or the note — one band, because
// no two of them are interesting at the same moment. an error outranks a hint: it is about the line
// that just ran, and the hint is only about the one being written.
fn menu_list<'a>(view: &'a PromptView<'a>) -> Paragraph<'a> {
    if view.menu.is_empty() {
        return Paragraph::new(match (view.note, view.hint) {
            (Some(note), _) => Line::styled(note, Style::new().red()),
            (None, Some(hint)) => Line::styled(hint, theme::base().fg(theme::MUTED)),
            (None, None) => Line::raw(""),
        });
    }

    let lines: Vec<Line> = view
        .menu
        .chunks(MENU_COLUMNS)
        .map(|row| {
            Line::from(
                row.iter()
                    .map(|option| Span::styled(format!("{option:<18}"), theme::heading()))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    Paragraph::new(lines)
}

pub(crate) fn commands(state: &str, page: usize) -> Vec<crate::command::Command> {
    use crate::command::Command;
    use ratatui::crossterm::event::KeyCode;
    let mut actions = Vec::new();
    if state == "ready" && page == 0 {
        actions.extend([
            Command::key("run", "Enter", KeyCode::Enter),
            Command::key("complete", "Tab", KeyCode::Tab),
            Command::key("exit", "Ctrl+D", KeyCode::Char('d')).control(),
        ]);
    } else if state != "ready" {
        actions.push(Command::key("cancel", "Ctrl+C", KeyCode::Char('c')).control());
    } else {
        actions.push(Command::key("command", "Esc", KeyCode::Esc));
    }
    actions.extend([
        Command::key("pane", "F4", KeyCode::F(4)),
        Command::key("help", "F1", KeyCode::F(1)),
    ]);
    actions
}

// the terminal's own caret sits where the buffer's does, so the block cursor lands on the character
// being edited rather than at the end of the line.
fn place_caret(frame: &mut Frame, view: &PromptView, input: Rect) {
    let (line, column) = view.caret;
    let scroll = input_scroll(view, input.height);
    let rows = inner(input).height;
    if line < usize::from(scroll) || line >= usize::from(scroll) + usize::from(rows) {
        return;
    }
    let row = (line as u16).saturating_sub(scroll);
    // the band's first row is its top border.
    let y = input.y + 1 + row.min(rows.saturating_sub(1));
    let x =
        input.x + (2 + column).saturating_sub(usize::from(input_column(view, input.width))) as u16;
    frame.set_cursor_position(Position::new(x.min(input.right().saturating_sub(1)), y));
}

// a buffer taller than the band scrolls so the caret stays visible, the way an editor does — unless
// the pane was scrolled by hand, in which case it stays where it was put until the next keystroke.
fn input_scroll(view: &PromptView, rows: u16) -> u16 {
    let lines = view.buffer.split('\n').count() as u16;
    let text = rows.saturating_sub(1).max(1);
    let ceiling = lines.saturating_sub(text);
    let caret_scroll = follow_input_scroll(view.caret.0, rows);
    view.input_scroll.unwrap_or(caret_scroll).min(ceiling)
}

pub(super) fn follow_input_scroll(line: usize, rows: u16) -> u16 {
    line.saturating_sub(usize::from(rows.saturating_sub(2)))
        .min(usize::from(u16::MAX)) as u16
}

fn input_column(view: &PromptView, width: u16) -> u16 {
    (view.caret.1 + 2)
        .saturating_sub(usize::from(width.saturating_sub(1)))
        .min(usize::from(u16::MAX)) as u16
}

/// how tall the input band is for a buffer, top border included.
pub(crate) fn input_rows(buffer: &str) -> u16 {
    // the border costs a row, so the band is one taller than the text it shows.
    (buffer.split('\n').count() as u16).clamp(1, MAX_INPUT_ROWS) + 1
}

/// how tall the menu band is for a given number of candidates.
pub(crate) fn menu_rows(candidates: usize, footer: bool) -> u16 {
    if candidates == 0 {
        // the note and the hint share the band, and both are one line.
        return u16::from(footer);
    }
    (candidates.div_ceil(MENU_COLUMNS) as u16).min(MAX_MENU_ROWS)
}

// a band's rows below its top border.
fn inner(band: Rect) -> Rect {
    Rect {
        y: band.y.saturating_add(1),
        height: band.height.saturating_sub(1),
        ..band
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;

mod bands;
pub(crate) use bands::Bands;

mod prompt_view;
pub(crate) use prompt_view::PromptView;
