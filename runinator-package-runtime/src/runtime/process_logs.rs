use runinator_platform::process_capture::ProcessEventSink;
use runinator_sandbox::LineSink;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

pub(crate) struct ProcessLogs {
    pub sink: Option<Arc<dyn LineSink>>,
    pub tail: Mutex<VecDeque<String>>,
    pub capture: Mutex<Option<(String, String)>>,
    pub truncated: AtomicBool,
}

impl ProcessEventSink for ProcessLogs {
    fn truncated(&self, _: &str) {
        self.truncated.store(true, Ordering::Release);
    }
    fn chunk(&self, stream: &str, content: String) {
        if let Ok(mut capture) = self.capture.lock()
            && let Some((stdout, stderr)) = capture.as_mut()
        {
            let target = if stream == "stderr" { stderr } else { stdout };
            let remaining = (4 * 1024 * 1024usize).saturating_sub(target.len());
            if content.len().saturating_add(1) > remaining {
                self.truncated.store(true, Ordering::Release);
            }
            let mut end = content.len().min(remaining);
            while !content.is_char_boundary(end) {
                end -= 1;
            }
            target.push_str(&content[..end]);
            if target.len() < 4 * 1024 * 1024 {
                target.push('\n');
            }
        }
        if let Some(sink) = &self.sink {
            let stream = if stream == "stderr" {
                runinator_sandbox::Stream::Stderr
            } else {
                runinator_sandbox::Stream::Stdout
            };
            sink.line(stream, &content);
        }
        if let Ok(mut tail) = self.tail.lock() {
            tail.push_back(content.chars().take(4096).collect());
            while tail.len() > 8 {
                tail.pop_front();
            }
        }
    }
}
