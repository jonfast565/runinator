#[allow(unused_imports)]
use super::*;

pub(super) struct MissingExport;

#[async_trait::async_trait]
impl PackageExportResolver for MissingExport {
    async fn resolve_package_export(
        &self,
        _id: uuid::Uuid,
    ) -> runinator_api::capabilities::CapabilityResult<
        runinator_models::packages::PackageInvocationTarget,
    > {
        Err(runinator_api::capabilities::CapabilityError::new(
            runinator_api::capabilities::CapabilityErrorKind::InvalidResponse,
            "export was removed",
        ))
    }
}
