use super::Stream;

/// receives output as it is produced while both pipes are drained concurrently.
pub trait LineSink: Send + Sync {
    fn line(&self, stream: Stream, text: &str);
}
