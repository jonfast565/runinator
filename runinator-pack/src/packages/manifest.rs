//! the `runinator-package.json` manifest: what a package declares about itself.

use std::fs;
use std::path::Path;

use runinator_models::packages::{
    DEFAULT_ALIAS, NewPackage, NewPackageExport, NewPackageVersion, PackageRuntimeSpec,
    validate_package_identifier, validate_package_namespace, validate_provider_exports,
};
use runinator_models::value::Value;
use serde::{Deserialize, Serialize};

use crate::errors::{PackError, Result};

/// the manifest file a package directory is identified by.
///
/// json rather than toml so the pack crate keeps its dependency set and so schemas deserialize
/// straight into [`runinator_models::providers::ParameterMetadata`] — the same shape every other
/// manifest in the repo uses (`.rexrapm` is json too).
pub const MANIFEST_FILE: &str = "runinator-package.json";

/// a package's declared identity, runtime, exports, and what to archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageManifest {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub runtime: PackageRuntimeSpec,
    pub exports: Vec<NewPackageExport>,
    /// the alias to move onto the published version. defaults to `latest`; an explicit `null`
    /// publishes without moving anything, which is how a release is staged before promotion.
    #[serde(default = "default_alias")]
    pub alias: Option<String>,
    /// extra path patterns to leave out of the archive, on top of [`super::archive::DEFAULT_EXCLUDES`].
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<runinator_models::providers::ProviderMetadata>,
}

fn default_alias() -> Option<String> {
    Some(DEFAULT_ALIAS.to_string())
}

impl PackageManifest {
    /// read and validate the manifest in a package directory.
    pub fn load(directory: &Path) -> Result<Self> {
        let path = directory.join(MANIFEST_FILE);
        if !path.is_file() {
            return Err(PackError::source(format!(
                "{} is not a code package: no {MANIFEST_FILE}",
                directory.display()
            )));
        }
        let text = fs::read_to_string(&path)?;
        let manifest: Self = serde_json::from_str(&text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// reject a manifest that would publish something unaddressable or uncallable.
    pub fn validate(&self) -> Result<()> {
        validate_ident("package name", &self.name)?;
        let namespace = self
            .namespace
            .as_deref()
            .ok_or_else(|| PackError::source("code package must declare a dotted `namespace`"))?;
        validate_namespace(namespace)?;
        if self.runtime.runtime.trim().is_empty() {
            return Err(PackError::source("runtime must name a runtime"));
        }
        self.runtime
            .validate()
            .map_err(|error| PackError::source(error.to_string()))?;
        if let Some(provider) = &self.provider {
            validate_provider_exports(provider, &self.exports)
                .map_err(|error| PackError::source(error.to_string()))?;
        }
        if self.exports.is_empty() {
            return Err(PackError::source(
                "a package must declare at least one export",
            ));
        }
        let mut seen = Vec::with_capacity(self.exports.len());
        for export in &self.exports {
            validate_ident("export name", &export.name)?;
            if export.handler.trim().is_empty() {
                return Err(PackError::source(format!(
                    "export '{}' has no handler",
                    export.name
                )));
            }
            if seen.contains(&export.name) {
                return Err(PackError::source(format!(
                    "export '{}' is declared twice",
                    export.name
                )));
            }
            seen.push(export.name.clone());
        }
        if let Some(alias) = &self.alias {
            validate_ident("alias", alias)?;
        }
        Ok(())
    }

    /// the publish request this manifest describes, for an archive with the given digest.
    pub fn publish_request(&self, artifact_digest: &str) -> NewPackageVersion {
        NewPackageVersion {
            package: NewPackage {
                name: self.name.clone(),
                namespace: self.namespace.clone(),
                description: self.description.clone(),
                // the server stamps the caller's org; a manifest never names one, so a pack cannot
                // publish into an org it does not belong to.
                org_id: None,
            },
            artifact_digest: artifact_digest.to_string(),
            manifest: self.as_value(),
            runtime: self.runtime.clone(),
            exports: self.exports.clone(),
            alias: self.alias.clone(),
        }
    }

    /// the manifest as stored verbatim on the version.
    pub fn as_value(&self) -> Value {
        serde_json::to_value(self)
            .map(Value::from)
            .unwrap_or(Value::Null)
    }

    /// the exports, sorted by name — the order the catalog and the CLI present them in.
    pub fn sorted_exports(&self) -> Vec<NewPackageExport> {
        let mut exports = self.exports.clone();
        exports.sort_by(|left, right| left.name.cmp(&right.name));
        exports
    }
}

fn validate_namespace(namespace: &str) -> Result<()> {
    validate_package_namespace("namespace", namespace)
        .map_err(|error| PackError::source(error.to_string()))
}

// package, namespace, export, and alias names all become part of a dotted call path
// (`packages.<namespace>.<package>.<export>`), so they have to survive being split on `.`.
fn validate_ident(what: &str, value: &str) -> Result<()> {
    validate_package_identifier(what, value).map_err(|error| PackError::source(error.to_string()))
}
