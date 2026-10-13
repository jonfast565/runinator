use runinator_models::{
    revisions::WorkflowRevision, semver::SemVer, types::RuninatorType, workflows::WorkflowGraph,
};
use runinator_platform::errors::SendableError;
use uuid::Uuid;

pub(super) struct CutoverWorkflowRevision {
    pub id: Uuid,
    pub old_digest: String,
    pub definition: serde_json::Value,
    pub version: SemVer,
    pub input_type: RuninatorType,
    pub output_type: RuninatorType,
    pub changed: bool,
}

impl CutoverWorkflowRevision {
    pub fn digest(&self) -> Result<String, SendableError> {
        let definition = WorkflowGraph::from_value(self.definition.clone().into())?;
        Ok(WorkflowRevision::contract_digest(
            self.version,
            &self.input_type,
            &self.output_type,
            &definition,
        ))
    }
}
