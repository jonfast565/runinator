#[allow(unused_imports)]
use super::*;

#[tower_lsp::async_trait]
pub trait MetadataSource: Send + Sync {
    async fn providers(&self) -> runinator_api::Result<Vec<ProviderMetadata>>;
    async fn settings(&self) -> runinator_api::Result<Vec<SettingSummary>>;
    async fn packages(&self) -> runinator_api::Result<Vec<PackageCatalogEntry>>;
}

#[tower_lsp::async_trait]
impl MetadataSource for AsyncApiClient<StaticLocator> {
    async fn providers(&self) -> runinator_api::Result<Vec<ProviderMetadata>> {
        self.fetch_providers().await
    }
    async fn settings(&self) -> runinator_api::Result<Vec<SettingSummary>> {
        self.list_settings().await
    }
    async fn packages(&self) -> runinator_api::Result<Vec<PackageCatalogEntry>> {
        self.fetch_package_catalog().await
    }
}
