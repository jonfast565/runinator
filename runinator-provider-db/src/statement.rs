use runinator_platform::errors::SendableError;
use serde::Deserialize;
use serde_json::Value;

use crate::engine::Engine;
use crate::errors::INVALID_STATEMENT;

/// the wire shape of a SQL statement.
#[derive(Debug, Default, Deserialize)]
pub struct StatementFields {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub sql: Option<String>,
    #[serde(default)]
    pub params: Option<Vec<Value>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

mod statement_spec;
pub use self::statement_spec::StatementSpec;

use std::collections::BTreeMap;
