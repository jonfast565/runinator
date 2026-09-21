use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum WorkflowWaitSeconds {
    Integer(i64),
    Expression(WorkflowObject),
}
