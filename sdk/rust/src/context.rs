use crate::{
    ArtifactOptions, InvocationRequest, ProcessRequest, ProcessResult, ProviderError, Result,
};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
static REQUEST_ID: AtomicU64 = AtomicU64::new(0);
/// Services scoped to one action invocation.
pub struct Context {
    pub request: InvocationRequest,
    started: Instant,
    emit: Mutex<Box<dyn FnMut(Value) -> Result<()> + Send>>,
}
impl Context {
    pub fn new(request: InvocationRequest) -> Self {
        Self::with_emitter(request, |frame| {
            let mut output = std::io::stdout().lock();
            writeln!(output, "{frame}")
                .and_then(|()| output.flush())
                .map_err(ProviderError::failed)
        })
    }
    pub fn with_emitter(
        request: InvocationRequest,
        emit: impl FnMut(Value) -> Result<()> + Send + 'static,
    ) -> Self {
        Self {
            request,
            started: Instant::now(),
            emit: Mutex::new(Box::new(emit)),
        }
    }
    pub fn workspace(&self) -> Option<&str> {
        self.request.workspace_path.as_deref()
    }
    pub fn idempotency_key(&self) -> Option<&str> {
        self.request.idempotency_key.as_deref()
    }
    pub fn deadline_seconds(&self) -> Result<f64> {
        let remaining = self.request.timeout_secs - self.started.elapsed().as_secs_f64();
        if !remaining.is_finite() || remaining <= 0.0 {
            return Err(ProviderError::new(
                "FUNC005",
                "packages.invocation_timeout",
                "invocation deadline expired",
            ));
        }
        Ok(remaining)
    }
    pub fn checkpoint(&self) -> Result<()> {
        if self.directory()?.join("cancel.signal").exists() {
            return Err(ProviderError::new(
                "FUNC006",
                "packages.invocation_canceled",
                "invocation canceled",
            ));
        }
        self.deadline_seconds().map(|_| ())
    }
    fn directory(&self) -> Result<&Path> {
        Path::new(&self.request.events_jsonl_path)
            .parent()
            .ok_or_else(|| ProviderError::invalid("event directory is required"))
    }
    pub fn operation_key<'a>(&'a self, explicit: Option<&'a str>) -> Result<&'a str> {
        let key = explicit
            .or(self.idempotency_key())
            .filter(|key| !key.trim().is_empty())
            .ok_or_else(|| ProviderError::invalid("an idempotency key is required"))?;
        Ok(key)
    }
    fn send(&self, frame: Value) -> Result<()> {
        (self.emit.lock().map_err(ProviderError::failed)?)(frame)
    }
    pub fn emit(&self, event: Value) -> Result<()> {
        self.checkpoint()?;
        self.send(json!({"protocol":1,"kind":"event","event":event}))
    }
    pub fn message(&self, message: &str) -> Result<()> {
        self.emit(json!({"type":"message","message":message}))
    }
    pub fn progress(&self, kind: &str, payload: Value) -> Result<()> {
        self.emit(json!({"type":"progress","kind":kind,"payload":payload}))
    }
    pub fn artifact(
        &self,
        name: &str,
        content: &[u8],
        options: ArtifactOptions,
    ) -> Result<PathBuf> {
        if name.is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\', '\0']) {
            return Err(ProviderError::invalid("artifact name must be a filename"));
        }
        self.checkpoint()?;
        fs::create_dir_all(&self.request.artifact_dir).map_err(ProviderError::failed)?;
        let target = Path::new(&self.request.artifact_dir).join(name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(ProviderError::failed)?;
        file.write_all(content).map_err(ProviderError::failed)?;
        drop(file);
        self.emit(json!({"type":"artifact","name":name,"uri":target,"size_bytes":content.len(),"mime_type":options.mime_type,"metadata":options.metadata}))?;
        Ok(target)
    }
    pub fn exec(&self, request: ProcessRequest) -> Result<ProcessResult> {
        self.checkpoint()?;
        if request.argv.is_empty() || request.argv.iter().any(|arg| arg.contains('\0')) {
            return Err(ProviderError::invalid("invalid argv"));
        }
        let id = format!(
            "{:08x}{:016x}{:08x}",
            std::process::id(),
            REQUEST_ID.fetch_add(1, Ordering::Relaxed),
            self.started.elapsed().subsec_nanos()
        );
        let response = self.directory()?.join(format!("host-{id}.json"));
        self.send(json!({"protocol":1,"kind":"host_request","id":id,"service":"process","argv":request.argv,"cwd":request.cwd,"environment":request.environment,"remove_environment":request.remove_environment}))?;
        loop {
            self.checkpoint()?;
            match fs::File::open(&response) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(error) => return Err(ProviderError::failed(error)),
                Ok(file) => {
                    let mut bytes = Vec::new();
                    file.take(8 * 1024 * 1024 + 1)
                        .read_to_end(&mut bytes)
                        .map_err(ProviderError::failed)?;
                    fs::remove_file(&response).map_err(ProviderError::failed)?;
                    if bytes.len() > 8 * 1024 * 1024 {
                        return Err(ProviderError::invalid("host response exceeded 8 MiB"));
                    }
                    let frame: Value =
                        serde_json::from_slice(&bytes).map_err(ProviderError::failed)?;
                    if frame["protocol"] != 1
                        || frame["kind"] != "host_response"
                        || frame["id"] != id
                    {
                        return Err(ProviderError::invalid("invalid host response frame"));
                    }
                    if let Some(error) = frame.get("error") {
                        return Err(ProviderError::failed(
                            error.as_str().unwrap_or("host service failed"),
                        ));
                    }
                    return serde_json::from_value(frame["result"].clone())
                        .map_err(ProviderError::failed);
                }
            }
        }
    }
}
