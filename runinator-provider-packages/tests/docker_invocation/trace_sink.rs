use std::sync::Mutex;

use runinator_sandbox::{LineSink, Stream};

#[derive(Default)]
pub(super) struct TraceSink {
    pub(super) lines: Mutex<Vec<String>>,
}

impl LineSink for TraceSink {
    fn line(&self, stream: Stream, text: &str) {
        if stream == Stream::Stderr {
            self.lines.lock().unwrap().push(text.to_owned());
        }
    }
}
