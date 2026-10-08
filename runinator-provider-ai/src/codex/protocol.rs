use runinator_platform::bounded_line::BoundedLine;
use runinator_platform::cancellation_token::CancellationToken;
use std::{
    collections::BTreeMap,
    io::{BufReader, Read, Write},
    process::ChildStdin,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use runinator_models::json;
use runinator_models::runs::ProviderExecutionEvent;
use runinator_models::runs::ProviderTerminalControl;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::ProviderEventSink;

use super::{CompletedTurn, MAX_EVENT_BYTES, MAX_EVENTS, MAX_LINE_BYTES, MAX_STDERR_BYTES};
use crate::errors::{CODEX_CANCELED, CODEX_EXIT_CODE, CODEX_INPUT, CODEX_PROTOCOL, CODEX_TIMEOUT};

pub(super) fn spawn_reader<R: Read + Send + 'static>(
    reader: R,
    stream: &'static str,
    sender: mpsc::SyncSender<Line>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        while let Ok(Some(line)) = BoundedLine::read(&mut reader, MAX_LINE_BYTES) {
            let content = String::from_utf8_lossy(&line.bytes).into_owned();
            if sender
                .send(Line {
                    stream,
                    content,
                    truncated: line.truncated,
                })
                .is_err()
            {
                break;
            }
        }
    })
}

pub(super) fn send_request(
    stdin: &mut ChildStdin,
    id: i64,
    method: &str,
    params: Value,
) -> Result<(), SendableError> {
    send_value(
        stdin,
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
    )
}

pub(super) fn send_notification(
    stdin: &mut ChildStdin,
    method: &str,
    params: Value,
) -> Result<(), SendableError> {
    send_value(
        stdin,
        json!({ "jsonrpc": "2.0", "method": method, "params": params }),
    )
}

fn send_value(stdin: &mut ChildStdin, value: Value) -> Result<(), SendableError> {
    serde_json::to_writer(&mut *stdin, &value).map_err(|error| CODEX_PROTOCOL.error(error))?;
    stdin
        .write_all(b"\n")
        .and_then(|()| stdin.flush())
        .map_err(|error| CODEX_PROTOCOL.error(format!("could not write Codex request: {error}")))
}

pub(super) fn agent_message_text(item: Option<&Value>) -> Option<String> {
    let item = item?;
    let kind = item.get("type").and_then(Value::as_str)?;
    if !matches!(kind, "agent_message" | "agentMessage") {
        return None;
    }
    item.get("text")
        .or_else(|| item.get("content"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

mod app_session;
pub(super) use app_session::AppSession;

mod line;
pub(super) use line::Line;

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
