#[allow(unused_imports)]
use super::*;

/// a point-in-time copy of the metadata used by `complete_source`.
#[derive(Clone, Default)]
pub struct MetadataSnapshot {
    pub providers: Vec<ProviderMetadata>,
    pub settings: Vec<SettingSummary>,
    pub packages: Vec<PackageCatalogEntry>,
}

impl MetadataSnapshot {
    pub fn compile_options(&self) -> runinator_rexrap::CompileOptions {
        runinator_rexrap::CompileOptions {
            providers: self.providers.clone(),
            packages: self.packages.clone(),
            ..Default::default()
        }
    }
}
