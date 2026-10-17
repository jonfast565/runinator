#[allow(unused_imports)]
use super::*;

/// options that fill in the WorkflowDefinition fields that the source does not carry.
#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub enabled: bool,
    /// fallback version when the source omits `vN`.
    pub default_version: SemVer,
    /// directory used to resolve `file("...")` includes.
    pub source_dir: Option<PathBuf>,
    /// provider metadata available while compiling, used to infer action output types.
    pub providers: Vec<ProviderMetadata>,
    /// strictness for author-time type diagnostics.
    pub type_policy: TypePolicy,
    /// pack-local or caller-supplied workflow signatures used to type subflow calls.
    pub workflow_signatures: Vec<WorkflowSignature>,
    /// Published package exports available to typed imports and provider authoring names.
    ///
    /// one list rather than two: the `packages.<pkg>` provider metadata the type passes check
    /// against is *derived* from this ([`Self::package_providers`]), so a caller cannot supply a
    /// catalog the compiler types against but cannot bind, or the reverse.
    pub packages: Vec<PackageCatalogEntry>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            default_version: SemVer::default(),
            source_dir: None,
            providers: Vec::new(),
            type_policy: TypePolicy::Strict,
            workflow_signatures: Vec::new(),
            packages: Vec::new(),
        }
    }
}

impl CompileOptions {
    /// the synthetic `packages.<pkg>` providers this option set's catalog implies.
    ///
    /// Exact selectors expose every release. Ordinary canonical and provider names and the
    /// `@latest` selector expose promoted releases, so type checking uses the same contract as
    /// immutable binding.
    pub fn package_providers(
        &self,
    ) -> Result<Vec<ProviderMetadata>, runinator_platform::validation::ValidationError> {
        let mut by_provider: std::collections::BTreeMap<String, Vec<&PackageCatalogEntry>> =
            std::collections::BTreeMap::new();
        for entry in &self.packages {
            let canonical = entry.canonical_provider_name();
            by_provider
                .entry(format!("{canonical}@{}", entry.version))
                .or_default()
                .push(entry);
            if entry.is_promoted() {
                by_provider
                    .entry(format!(
                        "{canonical}@{}",
                        runinator_models::artifacts::RevisionSelector::LATEST
                    ))
                    .or_default()
                    .push(entry);
                by_provider
                    .entry(canonical.clone())
                    .or_default()
                    .push(entry);
                if entry.provider_name() != canonical {
                    by_provider
                        .entry(entry.provider_name())
                        .or_default()
                        .push(entry);
                }
            }
        }
        by_provider
            .into_iter()
            .map(|(name, entries)| {
                let mut newest: std::collections::BTreeMap<&str, &PackageCatalogEntry> =
                    std::collections::BTreeMap::new();
                for entry in entries {
                    newest
                        .entry(entry.export_name.as_str())
                        .and_modify(|current| {
                            if entry.version > current.version {
                                *current = entry;
                            }
                        })
                        .or_insert(entry);
                }
                Ok(ProviderMetadata {
                    name,
                    actions: newest
                        .values()
                        .map(|entry| entry.action_metadata())
                        .collect::<Result<Vec<_>, _>>()?,
                    metadata: newest
                        .values()
                        .find_map(|entry| {
                            entry
                                .provider
                                .as_ref()
                                .map(|provider| provider.metadata.clone())
                        })
                        .unwrap_or_default(),
                })
            })
            .collect()
    }

    /// Exact-version contracts for editor clients; unpromoted releases require an explicit pin.
    pub fn package_version_providers(
        &self,
    ) -> Result<Vec<ProviderMetadata>, runinator_platform::validation::ValidationError> {
        Ok(self
            .package_providers()?
            .into_iter()
            .filter(|provider| provider.name.contains('@'))
            .collect())
    }

    /// Every provider a compile types against: the caller's plus the package contracts.
    pub fn all_providers(
        &self,
    ) -> Result<Vec<ProviderMetadata>, runinator_platform::validation::ValidationError> {
        let mut providers: std::collections::BTreeMap<String, ProviderMetadata> = self
            .providers
            .iter()
            .cloned()
            .map(|provider| (provider.name.clone(), provider))
            .collect();
        for mut provider in self.package_providers()? {
            if let Some(registered) = providers.remove(&provider.name) {
                provider
                    .actions
                    .extend(registered.actions.into_iter().filter(|action| action.pure));
            }
            providers.insert(provider.name.clone(), provider);
        }
        Ok(providers.into_values().collect())
    }

    /// Resolve a promoted authoring name or an exact canonical revision selector once at compile
    /// time; the resulting binding remains unchanged when promotion moves.
    pub fn resolve_package(&self, provider: &str, export: &str) -> Option<&PackageCatalogEntry> {
        self.packages
            .iter()
            .filter(|entry| entry.matches_call(provider, export))
            .max_by_key(|entry| entry.version)
    }
}
