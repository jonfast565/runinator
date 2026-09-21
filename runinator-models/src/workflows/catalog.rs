use super::*;
use crate::functions::FunctionBinding;

mod workflow_wait_seconds;
pub use self::workflow_wait_seconds::WorkflowWaitSeconds;

mod workflow_status;
pub use self::workflow_status::WorkflowStatus;

mod workflow_node_kind;
pub use self::workflow_node_kind::WorkflowNodeKind;

fn default_timeout_seconds() -> i64 {
    60
}

fn merge_action_configuration(configuration: Value, extra: Map) -> Result<WorkflowObject, String> {
    if extra.is_empty() {
        return WorkflowObject::from_value(configuration);
    }
    let mut merged = match configuration {
        Value::Object(object) => object,
        Value::Null => Map::new(),
        _ => return Err("action configuration must be an object".into()),
    };
    for (key, value) in extra {
        merged.entry(key).or_insert(value);
    }
    WorkflowObject::from_value(Value::Object(merged))
}

mod workflow_wait;
pub use workflow_wait::WorkflowWait;

mod workflow_action;
pub use workflow_action::WorkflowAction;
