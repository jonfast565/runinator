use super::*;
pub(super) struct ProviderProcessEventSink(pub(super) Arc<dyn ProviderEventSink>);
impl ProcessEventSink for ProviderProcessEventSink {
    fn chunk(&self, stream: &str, content: String) {
        self.0
            .emit(runinator_models::runs::ProviderExecutionEvent::Chunk {
                stream: stream.to_owned(),
                content,
            });
    }
}
