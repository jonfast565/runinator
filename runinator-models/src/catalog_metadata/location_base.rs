use super::*;

/// which region of a `WorkflowNode` a field reads from and writes to. node kinds do not all
/// store their inputs under `parameters`: `wait` uses `node.wait`, `loop` uses
/// `node.max_iterations`, `action` uses `node.action`, `condition` uses `node.transitions`, etc.
/// a generic editor uses this to get/set the right json path without per-kind logic.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LocationBase {
    Parameters,
    Wait,
    Condition,
    Action,
    Transitions,
    /// a direct path on the node object (e.g. `max_iterations`, `subflow.target`, `timeout_seconds`).
    TopLevel,
}
