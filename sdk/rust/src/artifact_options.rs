use serde_json::Value;
/// Artifact media type and metadata.
pub struct ArtifactOptions {
    pub mime_type: String,
    pub metadata: Value,
}
impl Default for ArtifactOptions {
    fn default() -> Self {
        Self {
            mime_type: "application/octet-stream".into(),
            metadata: serde_json::json!({}),
        }
    }
}
