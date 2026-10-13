use runinator_models::runs::ProviderTerminalControl;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    thread::JoinHandle,
    time::Duration,
};

pub(super) struct InvocationControlGuard {
    done: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    path: std::path::PathBuf,
}

impl InvocationControlGuard {
    pub fn start(
        events_path: &str,
        controls: Option<Receiver<ProviderTerminalControl>>,
        token: CancellationToken,
        failure: Arc<std::sync::Mutex<Option<SendableError>>>,
    ) -> Result<Self, SendableError> {
        let parent = std::path::Path::new(events_path)
            .parent()
            .ok_or_else(|| super::INVALID_REQUEST.error("effect work directory is missing"))?
            .to_path_buf();
        let path = parent.join("package-controls.jsonl");
        let _ = std::fs::remove_file(parent.join("cancel.signal"));
        let _ = std::fs::remove_file(&path);
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|error| super::INVALID_REQUEST.error(error.to_string()))?;
        let done = Arc::new(AtomicBool::new(false));
        let stopped = done.clone();
        let thread = std::thread::spawn(move || {
            let mut written = 0usize;
            while !stopped.load(Ordering::Acquire) {
                if token.is_cancelled() {
                    let _ = std::fs::write(parent.join("cancel.signal"), b"cancel");
                    break;
                }
                if let Some(controls) = &controls
                    && let Ok(control) = controls.try_recv()
                {
                    if let Ok(encoded) = serde_json::to_string(&control) {
                        if encoded.len() > 64 * 1024
                            || written.saturating_add(encoded.len() + 1) > 8 * 1024 * 1024
                        {
                            if let Ok(mut failure) = failure.lock() {
                                *failure =
                                    Some(super::INVALID_REQUEST.error(
                                        "package terminal controls exceeded their byte budget",
                                    ));
                            }
                            token.cancel();
                            let _ = std::fs::write(parent.join("cancel.signal"), b"cancel");
                            break;
                        }
                        if writeln!(file, "{encoded}").is_err() || file.flush().is_err() {
                            break;
                        }
                        written += encoded.len() + 1;
                    }
                    continue;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Ok(Self {
            done,
            thread: Some(thread),
            path,
        })
    }
}

impl Drop for InvocationControlGuard {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}
