use serde::Deserialize;
/// Worker-provided invocation services; values are never published as package metadata.
#[derive(Debug, Deserialize)]
pub struct InvocationRequest {
    pub timeout_secs: f64,
    pub artifact_dir: String,
    pub events_jsonl_path: String,
    pub workspace_path: Option<String>,
    pub idempotency_key: Option<String>,
}
