use crate::value::Value;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Regenerated contract and matching trusted SDK files for the published archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageSchemaResult {
    pub manifest: Value,
    pub sdk_sources: BTreeMap<String, String>,
}
