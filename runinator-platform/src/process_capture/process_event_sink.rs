/// receives decoded stdout/stderr lines without imposing a provider event schema.
pub trait ProcessEventSink: Send + Sync {
    /// A bounded reader drained bytes that could not be represented in one protocol/log frame.
    fn truncated(&self, _stream: &str) {}
    fn chunk(&self, stream: &str, content: String);
}
