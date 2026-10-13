//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use runinator_models::packages::PackageInvocationTarget;
use uuid::Uuid;

#[async_trait]
pub trait PackageExportResolver: Send + Sync {
    async fn resolve_package_export(
        &self,
        export_id: Uuid,
    ) -> CapabilityResult<PackageInvocationTarget>;
}

#[async_trait]
impl<L: ServiceLocator> PackageExportResolver for AsyncApiClient<L> {
    async fn resolve_package_export(
        &self,
        export_id: Uuid,
    ) -> CapabilityResult<PackageInvocationTarget> {
        AsyncApiClient::resolve_package_export(self, export_id)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: PackageExportResolver + ?Sized> PackageExportResolver for std::sync::Arc<T> {
    async fn resolve_package_export(
        &self,
        export_id: Uuid,
    ) -> CapabilityResult<PackageInvocationTarget> {
        (**self).resolve_package_export(export_id).await
    }
}
