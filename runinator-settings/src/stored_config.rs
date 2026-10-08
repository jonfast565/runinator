use runinator_models::value::Value;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct StoredConfig {
    pub value: Value,
    pub schema: Value,
}
