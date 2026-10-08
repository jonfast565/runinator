//! concurrent child-process output capture and generic event streaming.

use std::io::{BufRead, BufReader, Read};
use std::process::Child;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

fn join_stream(handle: Option<JoinHandle<String>>) -> String {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

fn spawn_stream<R>(
    reader: R,
    stream: &'static str,
    sink: Option<Arc<dyn ProcessEventSink>>,
    retain: bool,
) -> JoinHandle<String>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || drain_stream(reader, stream, sink.as_ref(), retain))
}

fn drain_stream<R>(
    reader: R,
    stream: &'static str,
    sink: Option<&Arc<dyn ProcessEventSink>>,
    retain: bool,
) -> String
where
    R: Read,
{
    let mut retained = String::new();
    for line in BufReader::new(reader).split(b'\n') {
        let raw = match line {
            Ok(raw) => raw,
            Err(error) => {
                emit(sink, "stderr", format!("failed to read {stream}: {error}"));
                break;
            }
        };
        let line = String::from_utf8_lossy(&raw);
        let line = line.trim_end_matches('\r');
        emit(sink, stream, line.to_string());
        if retain {
            retained.push_str(line);
            retained.push('\n');
        }
    }
    retained
}

fn emit(sink: Option<&Arc<dyn ProcessEventSink>>, stream: &str, content: String) {
    let Some(sink) = sink else {
        return;
    };

    sink.chunk(stream, content);
}

#[cfg(test)]
#[path = "process_capture_tests.rs"]
mod tests;

mod process_event_sink;
pub use process_event_sink::ProcessEventSink;
mod process_output;
pub use process_output::ProcessOutput;

mod process_output_pump;
pub use process_output_pump::ProcessOutputPump;
