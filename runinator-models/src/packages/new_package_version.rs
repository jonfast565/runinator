#[allow(unused_imports)]
use super::*;

/// a request to publish one version of a package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewPackageVersion {
    pub package: NewPackage,
    pub artifact_digest: String,
    /// the parsed manifest, kept verbatim so a republish can be compared against what was published.
    #[serde(default)]
    pub manifest: Value,
    pub runtime: PackageRuntimeSpec,
    pub exports: Vec<NewPackageExport>,
    /// move this alias onto the new version once it is published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

impl Validate for NewPackageVersion {
    fn validate(&self) -> Result<(), ValidationError> {
        self.package.validate()?;
        self.runtime.validate()?;
        let manifest_package: NewPackage = self
            .manifest
            .decode()
            .map_err(|error| ValidationError::new("manifest", error.to_string()))?;
        let manifest_runtime: PackageRuntimeSpec = self
            .manifest
            .get("runtime")
            .ok_or_else(|| ValidationError::new("manifest.runtime", "is required"))?
            .decode()
            .map_err(|error| ValidationError::new("manifest.runtime", error.to_string()))?;
        let manifest_exports: Vec<NewPackageExport> = self
            .manifest
            .get("exports")
            .ok_or_else(|| ValidationError::new("manifest.exports", "is required"))?
            .decode()
            .map_err(|error| ValidationError::new("manifest.exports", error.to_string()))?;
        if manifest_package.name != self.package.name
            || manifest_package.namespace != self.package.namespace
            || manifest_package.description != self.package.description
            || manifest_runtime != self.runtime
            || manifest_exports != self.exports
        {
            return Err(ValidationError::new(
                "manifest",
                "identity, runtime, and exports must match the publish request",
            ));
        }
        if !runinator_hash::is_valid_digest(&self.artifact_digest) {
            return Err(ValidationError::new(
                "artifact_digest",
                "must be a sha256: digest with 64 hexadecimal characters",
            ));
        }
        if let Some(alias) = &self.alias {
            validate_package_identifier("alias", alias)?;
        }
        if self.exports.is_empty() {
            return Err(ValidationError::new(
                "exports",
                "must contain at least one export",
            ));
        }
        if self.exports.len() > 256 {
            return Err(ValidationError::new(
                "exports",
                "must contain at most 256 exports",
            ));
        }
        let mut names = std::collections::BTreeSet::new();
        for (index, export) in self.exports.iter().enumerate() {
            export.validate_at(index)?;
            if !names.insert(&export.name) {
                return Err(ValidationError::new(
                    "exports",
                    "export names must be unique",
                ));
            }
        }
        if let Some(provider) = provider_metadata(&self.manifest)? {
            validate_provider_exports(&provider, &self.exports)?;
        }
        Ok(())
    }
}

impl NewPackageVersion {
    /// Translate a canonical source manifest into its immutable publish request.
    pub fn from_manifest(
        manifest: Value,
        artifact_digest: String,
    ) -> Result<Self, ValidationError> {
        let required = |name: &str| {
            manifest
                .get(name)
                .ok_or_else(|| ValidationError::new(format!("manifest.{name}"), "is required"))
        };
        let package: NewPackage = manifest
            .decode()
            .map_err(|error| ValidationError::new("manifest", error.to_string()))?;
        let runtime = required("runtime")?
            .decode()
            .map_err(|error| ValidationError::new("manifest.runtime", error.to_string()))?;
        let exports = required("exports")?
            .decode()
            .map_err(|error| ValidationError::new("manifest.exports", error.to_string()))?;
        let alias = match manifest.get("alias") {
            Some(Value::Null) => None,
            Some(value) => Some(
                value
                    .decode()
                    .map_err(|error| ValidationError::new("manifest.alias", error.to_string()))?,
            ),
            None => Some(DEFAULT_ALIAS.to_owned()),
        };
        let request = Self {
            package,
            artifact_digest,
            runtime,
            exports,
            alias,
            manifest,
        };
        request.validate()?;
        Ok(request)
    }
}
