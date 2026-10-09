use crate::commands::Result;
use chrono::{DateTime, Utc};
use runinator_models::value::Value;
use serde::Serialize;
use std::io::{self, IsTerminal, Write};

pub fn json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

pub fn time(value: Option<DateTime<Utc>>) -> String {
    value
        .map(|value| value.to_rfc3339())
        .unwrap_or_else(|| "-".into())
}

pub fn terminal_width() -> usize {
    ratatui::crossterm::terminal::size()
        .map(|(columns, _)| columns as usize)
        .unwrap_or(80)
        .max(40)
}

/// Controls repeated command output. Human-facing watches redraw in place on a terminal and emit
/// separated snapshots when redirected; JSON is always an append-only stream of documents.
pub struct LiveDisplay {
    first: bool,
    in_place: bool,
    machine_output: bool,
}

impl LiveDisplay {
    pub fn new(machine_output: bool) -> Self {
        Self {
            first: true,
            in_place: !machine_output && io::stdout().is_terminal(),
            machine_output,
        }
    }

    pub fn begin_frame(&mut self) {
        if !self.first {
            if self.in_place {
                // Clear the previous frame and return to the top-left. Keeping the first frame in
                // normal scrollback avoids erasing the command that launched the watch.
                print!("\x1b[2J\x1b[H");
            } else if !self.machine_output {
                println!();
            }
        }
        self.first = false;
    }

    pub fn flush(&self) -> io::Result<()> {
        io::stdout().flush()
    }
}

pub fn value(value: &Value, json_output: bool) -> Result<()> {
    if json_output {
        return json(value);
    }
    print!("{}", runinator_platform::formatting::value_table(value)?);
    Ok(())
}
