use runinator_sandbox::{LineSink, Stream};
use std::sync::Arc;

/// Build/discovery stdout is diagnostic text; it cannot issue invocation RPC or provider events.
pub(super) struct PreparationLogs(pub Option<Arc<dyn LineSink>>);
impl LineSink for PreparationLogs {
    fn line(&self, _: Stream, line: &str) {
        if let Some(sink) = &self.0 {
            sink.line(Stream::Stderr, line);
        }
    }
}
pub(super) fn diagnostic_sink(sink: Option<Arc<dyn LineSink>>) -> Option<Arc<dyn LineSink>> {
    sink.map(|sink| Arc::new(PreparationLogs(Some(sink))) as Arc<dyn LineSink>)
}
