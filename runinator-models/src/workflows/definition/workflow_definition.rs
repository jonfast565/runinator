#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowDefinition {
    pub id: Option<Uuid>,
    pub name: String,
    /// Stable authoring key for this logical workflow. Display-name edits and namespace moves do
    /// not change it. Every persisted workflow has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// the namespace that qualifies this workflow's identity, from a `namespace <path>` header.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// the organization (tenant) that owns this workflow. `None` means platform-global.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_id: Option<Uuid>,
    #[serde(default)]
    pub version: SemVer,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub input_type: RuninatorType,
    /// Published return contract; omitted declarations remain unknown (`Any`).
    #[serde(default)]
    pub output_type: RuninatorType,
    #[serde(default)]
    pub definition: WorkflowGraph,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
}

impl WorkflowDefinition {
    /// The durable key used when source does not carry the UUID directly.
    pub fn artifact_key(&self) -> &str {
        self.key
            .as_deref()
            .expect("validated workflow definitions have a stable key")
    }

    /// The current human-facing path. This is an alias for the UUID, not the artifact identity.
    pub fn artifact_path(&self) -> crate::artifacts::ArtifactPath {
        crate::artifacts::ArtifactPath::new(self.namespace.clone(), self.artifact_key().to_string())
    }
}

impl runinator_platform::validation::Validate for WorkflowDefinition {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        use runinator_platform::validation::SHORT_TEXT_MAX;
        use runinator_platform::validation::identifier;
        use runinator_platform::validation::required_text;
        use runinator_platform::validation::serialized;

        required_text("name", &self.name, SHORT_TEXT_MAX)?;
        let key = self.key.as_deref().ok_or_else(|| {
            runinator_platform::validation::ValidationError::new("key", "is required")
        })?;
        identifier("key", key)?;
        let namespace = self.namespace.as_deref().ok_or_else(|| {
            runinator_platform::validation::ValidationError::new("namespace", "is required")
        })?;
        required_text("namespace", namespace, SHORT_TEXT_MAX)?;
        serialized("workflow", self)?;
        Ok(())
    }
}
