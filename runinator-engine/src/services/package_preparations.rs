use runinator_models::packages::{PackageDetail, PackageWorkerPreparation};
use runinator_platform::errors::SendableError;
use runinator_store::{EngineStore, roles::ReplicaStore};
use std::sync::Arc;
use uuid::Uuid;

/// Package-scoped application boundary for worker preparation observations.
pub struct PackagePreparations<T> {
    store: Arc<T>,
}
impl<T: ReplicaStore + EngineStore> PackagePreparations<T> {
    pub fn new(store: Arc<T>) -> Self {
        Self { store }
    }
    pub async fn list(
        &self,
        detail: &PackageDetail,
        org_id: Option<Uuid>,
    ) -> Result<Vec<PackageWorkerPreparation>, SendableError> {
        crate::repository::package_preparations::package_preparations(
            self.store.clone(),
            detail,
            org_id,
        )
        .await
    }
}
