use runinator_models::runs::{ProviderExecutionEvent, ProviderTerminalControl};
use runinator_plugin::provider::ProviderEventSink;
use std::{
    io::Write,
    sync::{Mutex, mpsc::Receiver},
};

pub(crate) struct ProtocolSink {
    pub controls: Mutex<Option<Receiver<ProviderTerminalControl>>>,
}

impl ProviderEventSink for ProtocolSink {
    fn emit(&self, event: ProviderExecutionEvent) {
        let frame = runinator_models::json!({"protocol": 1, "kind": "event", "event": event});
        let stdout = std::io::stdout();
        let mut output = stdout.lock();
        let _ = writeln!(output, "{frame}");
        let _ = output.flush();
    }
    fn take_terminal_control(&self) -> Option<Receiver<ProviderTerminalControl>> {
        self.controls.lock().ok()?.take()
    }
}
