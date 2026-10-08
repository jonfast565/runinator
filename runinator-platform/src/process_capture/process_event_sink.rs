/// receives decoded stdout/stderr lines without imposing a provider event schema.
pub trait ProcessEventSink: Send + Sync {
    fn chunk(&self, stream: &str, content: String);
}
