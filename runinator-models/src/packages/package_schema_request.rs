use std::collections::BTreeMap;

use runinator_platform::validation::{Validate, ValidationError};
use serde::{Deserialize, Serialize};

use super::{NewPackage, PackageRuntimeSpec};
use crate::value::Value;

/// Authored source text and policy metadata for passive schema regeneration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageSchemaRequest {
    pub manifest: Value,
    pub sources: BTreeMap<String, String>,
}

impl PackageSchemaRequest {
    pub fn package(&self) -> Result<NewPackage, ValidationError> {
        self.manifest
            .decode()
            .map_err(|error| ValidationError::new("manifest", error.to_string()))
    }
}

impl Validate for PackageSchemaRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        self.package()?.validate()?;
        let runtime: PackageRuntimeSpec = self
            .manifest
            .get("runtime")
            .ok_or_else(|| ValidationError::new("manifest.runtime", "is required"))?
            .decode()
            .map_err(|error| ValidationError::new("manifest.runtime", error.to_string()))?;
        runtime.validate()?;
        if self.sources.is_empty()
            || self.sources.len() > 10000
            || self.sources.iter().any(|(path, text)| {
                text.len() > 2 * 1024 * 1024
                    || path.starts_with('/')
                    || path.len() > 4096
                    || path.chars().any(|c| c.is_control() || c == ':')
                    || path.contains('\\')
                    || path.split('/').any(|part| matches!(part, "" | "." | ".."))
            })
            || self.sources.values().map(String::len).sum::<usize>() > 64 * 1024 * 1024
            || self.manifest.to_string().len() > 1024 * 1024
        {
            return Err(ValidationError::new(
                "sources",
                "requires at most 10000 relative source files up to 2 MiB each, totaling 64 MiB and a manifest up to 1 MiB",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "package_schema_request_tests.rs"]
mod tests;
