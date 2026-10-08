//! Disposable child execution for adapter request/response operations.
use super::*;

pub(super) enum DynamicOperation {
    Handle,
    Poll,
    Validate,
}

impl DynamicOperation {
    pub(super) async fn invoke<Request: serde::Serialize, Response: serde::de::DeserializeOwned>(
        &self,
        path: &Path,
        request: &Request,
        limits: HostLimits,
    ) -> Result<Response, String> {
        let (command, request_error, timeout_error, exit_error, output_error) = match self {
            Self::Handle => (
                "--child-handle",
                "adapter request exceeds limit",
                "adapter invocation timed out",
                "adapter child exited with",
                "adapter output exceeds limit",
            ),
            Self::Poll => (
                "--child-poll",
                "adapter poll request exceeds limit",
                "adapter poll invocation timed out",
                "adapter poll child exited with",
                "adapter poll output exceeds limit",
            ),
            Self::Validate => (
                "--child-validate",
                "adapter validation request exceeds limit",
                "adapter validation timed out",
                "adapter validation child exited with",
                "adapter validation output exceeds limit",
            ),
        };
        let request_file = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
        let response_file = tempfile::NamedTempFile::new().map_err(|error| error.to_string())?;
        let request_bytes = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        if request_bytes.len() > limits.body_bytes {
            return Err(request_error.into());
        }
        std::fs::write(request_file.path(), request_bytes).map_err(|error| error.to_string())?;
        let mut child = Command::new(adapter_child_executable()?)
            .arg(command)
            .arg(path)
            .arg(request_file.path())
            .arg(response_file.path())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| error.to_string())?;
        let status = timeout(limits.timeout, child.wait())
            .await
            .map_err(|_| timeout_error.to_string())?
            .map_err(|error| error.to_string())?;
        if !status.success() {
            return Err(format!("{exit_error} {status}"));
        }
        let bytes = std::fs::read(response_file.path()).map_err(|error| error.to_string())?;
        if bytes.len() > limits.output_bytes {
            return Err(output_error.into());
        }
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
#[path = "dynamic_operation_tests.rs"]
mod tests;
