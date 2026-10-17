#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WorkflowSubflow {
    /// The durable target selected at authoring/import time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<ArtifactRef>,
    /// Temporary source-level `@revision(N|latest)` selector. Pack/import resolution replaces
    /// this with `target.revision_pin` before the definition is persisted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<RevisionSelector>,
    #[serde(default)]
    pub run_name: Option<Value>,
    #[serde(default)]
    pub reuse_open_run: bool,
    #[serde(default, rename = "type")]
    pub subflow_type: WorkflowSubflowType,
}

impl WorkflowSubflow {
    /// Return the UUID only when the canonical reference names a workflow.
    pub fn target_workflow_id(&self) -> Option<Uuid> {
        self.target
            .as_ref()
            .filter(|reference| reference.kind == ArtifactKind::Workflow)
            .map(|reference| reference.id)
    }

    pub fn authored_path(&self) -> Option<ArtifactPath> {
        self.target
            .as_ref()
            .and_then(|reference| reference.authored_path.clone())
    }
}
