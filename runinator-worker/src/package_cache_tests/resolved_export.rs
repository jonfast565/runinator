use runinator_api::capabilities::{CapabilityResult, PackageExportResolver};
use runinator_models::packages::PackageInvocationTarget;

pub(super) struct ResolvedExport(pub(super) PackageInvocationTarget);

#[async_trait::async_trait]
impl PackageExportResolver for ResolvedExport {
    async fn resolve_package_export(
        &self,
        _id: uuid::Uuid,
    ) -> CapabilityResult<PackageInvocationTarget> {
        Ok(self.0.clone())
    }
}
