#[allow(unused_imports)]
use super::*;

pub(super) struct EventSink {
    pub sink: Option<Arc<dyn ProviderEventSink>>,
    pub cancellation: CancellationToken,
    pub failure: Arc<std::sync::Mutex<Option<SendableError>>>,
}

impl LineSink for EventSink {
    fn line(&self, stream: Stream, text: &str) {
        if stream == Stream::Stdout
            && let Ok(frame) = serde_json::from_str::<serde_json::Value>(text)
            && frame.get("protocol").is_some()
        {
            if let Err(error) = self.frame(&frame) {
                if let Ok(mut failure) = self.failure.lock() {
                    *failure = Some(error);
                }
                self.cancellation.cancel();
            }
            return;
        }
        self.emit(ProviderExecutionEvent::Chunk {
            stream: stream.as_str().to_string(),
            content: text.to_string(),
        });
    }
}

impl EventSink {
    fn emit(&self, event: ProviderExecutionEvent) {
        if let Some(sink) = &self.sink {
            sink.emit(event);
        }
    }

    fn frame(&self, frame: &serde_json::Value) -> Result<(), SendableError> {
        if frame.get("protocol").and_then(|version| version.as_u64()) != Some(1) {
            return Err(INVALID_REQUEST.error("unsupported package protocol version"));
        }
        match frame.get("kind").and_then(|kind| kind.as_str()) {
            Some("host_request") => self.host_request(frame),
            Some("event") => {
                let event = serde_json::from_value(
                    frame
                        .get("event")
                        .cloned()
                        .ok_or_else(|| INVALID_REQUEST.error("event frame has no event"))?,
                )
                .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
                self.emit(event);
                Ok(())
            }
            _ => Err(INVALID_REQUEST.error("unsupported package protocol frame")),
        }
    }

    fn host_request(&self, _frame: &serde_json::Value) -> Result<(), SendableError> {
        Err(INVALID_REQUEST.error("host-process services require an invocation runtime boundary"))
    }
}
