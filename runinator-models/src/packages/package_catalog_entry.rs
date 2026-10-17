#[allow(unused_imports)]
use super::*;

/// one export as the rest of the system sees it: everything needed to type a call, pin it, and
/// dispatch it, flattened out of the package/version/export nesting.
///
/// this is the compile-time and catalog view. it is deliberately denormalised — a compiler running
/// offline against a pack's own sources has no database to join through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageCatalogEntry {
    #[serde(
        default,
        skip_serializing_if = "crate::packages::PackageExportImplementation::is_handler"
    )]
    pub implementation: PackageExportImplementation,
    pub package_id: Uuid,
    pub package_name: String,
    /// the namespace qualifying the package name, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    pub version_id: Uuid,
    /// the package version this entry describes, monotonic per package.
    pub version: i64,
    pub export_id: Uuid,
    pub export_name: String,
    pub artifact_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub input: Vec<ParameterMetadata>,
    #[serde(default)]
    pub output: Vec<ResultMetadata>,
    /// the aliases currently resolving to this entry's version, e.g. `["production", "latest"]`.
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<crate::providers::ProviderMetadata>,
}

impl PackageCatalogEntry {
    pub fn package_path(&self) -> String {
        self.namespace
            .as_ref()
            .map(|namespace| format!("{namespace}.{}", self.package_name))
            .unwrap_or_else(|| self.package_name.clone())
    }

    pub fn canonical_provider_name(&self) -> String {
        super::packaged_provider_name(self.namespace.as_deref(), &self.package_name)
    }

    /// An explicit revision selects its immutable release. Ordinary calls and the `@latest`
    /// selector both use the promoted `latest` alias; the selector only records that intent.
    pub fn matches_call(&self, provider: &str, export: &str) -> bool {
        let (provider, selector) = match provider.rsplit_once('@') {
            Some((provider, crate::artifacts::RevisionSelector::LATEST)) => {
                (provider, Some(crate::artifacts::RevisionSelector::Latest))
            }
            Some((provider, version)) => {
                let Ok(version) = version.parse::<i64>() else {
                    return false;
                };
                if version <= 0 {
                    return false;
                }
                (
                    provider,
                    Some(crate::artifacts::RevisionSelector::Pinned(version)),
                )
            }
            None => (provider, None),
        };
        self.export_name == export
            && (self.provider_name() == provider || self.canonical_provider_name() == provider)
            && match selector {
                Some(crate::artifacts::RevisionSelector::Pinned(version)) => {
                    self.version == version
                }
                Some(crate::artifacts::RevisionSelector::Latest) | None => self.is_promoted(),
            }
    }

    pub fn is_promoted(&self) -> bool {
        self.version == super::PROVISIONAL_PACKAGE_VERSION
            || self
                .aliases
                .iter()
                .any(|alias| alias == super::DEFAULT_ALIAS)
    }

    /// the provider name this export is authored under, e.g. `packages.image_tools`.
    ///
    /// the namespace is folded in so two orgs' packages of the same name stay distinguishable in a
    /// catalog that is keyed by provider name.
    pub fn provider_name(&self) -> String {
        if let Some(provider) = &self.provider {
            return provider.name.clone();
        }
        super::packaged_provider_name(self.namespace.as_deref(), &self.package_name)
    }

    /// the action metadata a compiler and the editor type this call against.
    pub fn action_metadata(&self) -> Result<ActionMetadata, ValidationError> {
        super::export_action_metadata(
            self.provider.as_ref(),
            &self.export_name,
            self.description.as_deref(),
            &self.input,
            &self.output,
        )
    }

    /// the binding a compiled workflow records so it keeps calling exactly this version.
    pub fn binding(&self) -> PackageBinding {
        PackageBinding {
            implementation: self.implementation,
            package_id: self.package_id,
            package_name: self.package_name.clone(),
            namespace: self.namespace.clone(),
            version_id: self.version_id,
            version: self.version,
            export_id: self.export_id,
            export_name: self.export_name.clone(),
            artifact_digest: self.artifact_digest.clone(),
            authoring_provider: self.provider.as_ref().map(|provider| provider.name.clone()),
        }
    }
}
