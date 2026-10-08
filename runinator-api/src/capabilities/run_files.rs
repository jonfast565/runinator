//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait RunFileSource: Send + Sync {
    async fn download_workflow_file_for_run(
        &self,
        file_id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<Vec<u8>>;
}

#[async_trait]
impl<L: ServiceLocator> RunFileSource for AsyncApiClient<L> {
    async fn download_workflow_file_for_run(
        &self,
        file_id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<Vec<u8>> {
        AsyncApiClient::download_workflow_file_for_run(self, file_id, run_id)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: RunFileSource + ?Sized> RunFileSource for std::sync::Arc<T> {
    async fn download_workflow_file_for_run(
        &self,
        file_id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<Vec<u8>> {
        (**self)
            .download_workflow_file_for_run(file_id, run_id)
            .await
    }
}
