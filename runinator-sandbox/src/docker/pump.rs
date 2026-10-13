//! draining a child's stdout and stderr without letting either block or grow without bound.

use std::io::{BufReader, Read};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crate::runner::{LineSink, Stream};

/// spawn a thread that reads `reader` to end-of-stream, keeping at most `max_bytes` and handing
/// every line to `sink` as it arrives.
///
/// the thread is what makes this correct rather than an optimisation: a child writing more than a
/// pipe buffer blocks until someone reads, and a parent that only reads *after* the child exits
/// therefore waits forever on a child that is waiting on it.
pub fn spawn<R>(
    reader: R,
    stream: Stream,
    max_bytes: usize,
    sink: Option<Arc<dyn LineSink>>,
) -> JoinHandle<Drained>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let mut collected = String::new();
        let mut truncated = false;
        let mut reader = BufReader::new(reader);
        while let Ok(Some(raw)) =
            runinator_platform::bounded_line::BoundedLine::read(&mut reader, max_bytes.max(1))
        {
            truncated |= raw.truncated;
            let line = String::from_utf8_lossy(&raw.bytes);
            let line = line.trim_end_matches('\r');
            if !raw.truncated
                && let Some(sink) = &sink
            {
                // the sink sees every line even once the buffer is full: streaming a log and
                // retaining one are different budgets, and dropping live output would hide the tail
                // of exactly the run someone is watching.
                sink.line(stream, line);
            }
            if collected.len() + line.len() + 1 > max_bytes {
                truncated = true;
                continue;
            }
            collected.push_str(line);
            collected.push('\n');
        }
        Drained {
            text: collected,
            truncated,
        }
    })
}

mod drained;
pub use drained::Drained;

mod recording_sink;
pub use recording_sink::RecordingSink;
