//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait RunSecretReader: Send + Sync {
    async fn fetch_credential_by_id_for_run(
        &self,
        id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<String>;
}

#[async_trait]
impl<L: ServiceLocator> RunSecretReader for AsyncApiClient<L> {
    async fn fetch_credential_by_id_for_run(
        &self,
        id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<String> {
        AsyncApiClient::fetch_credential_by_id_for_run(self, id, run_id)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: RunSecretReader + ?Sized> RunSecretReader for std::sync::Arc<T> {
    async fn fetch_credential_by_id_for_run(
        &self,
        id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<String> {
        (**self).fetch_credential_by_id_for_run(id, run_id).await
    }
}
