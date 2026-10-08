use runinator_platform::errors::SendableError;

/// Host observations consumed by local-runtime HTTP endpoints.
#[async_trait::async_trait]
pub trait LocalRuntimeStatusSource: Send + Sync {
    async fn supervisor_status(&self) -> Result<serde_json::Value, SendableError>;
    async fn local_runtime_status(&self) -> Result<serde_json::Value, SendableError>;
}
