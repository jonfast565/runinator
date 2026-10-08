//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait WorkspaceObjectTransport: Send + Sync {
    async fn workspace_object(
        &self,
        checkout: Uuid,
        replica: Uuid,
        id: &str,
    ) -> CapabilityResult<Option<Vec<u8>>>;
    async fn upload_workspace_pack(
        &self,
        checkout: Uuid,
        replica: Uuid,
        bytes: Vec<u8>,
    ) -> CapabilityResult<()>;
}

#[async_trait]
impl<L: ServiceLocator> WorkspaceObjectTransport for AsyncApiClient<L> {
    async fn workspace_object(
        &self,
        checkout: Uuid,
        replica: Uuid,
        id: &str,
    ) -> CapabilityResult<Option<Vec<u8>>> {
        AsyncApiClient::workspace_object(self, checkout, replica, id)
            .await
            .map_err(Into::into)
    }
    async fn upload_workspace_pack(
        &self,
        checkout: Uuid,
        replica: Uuid,
        bytes: Vec<u8>,
    ) -> CapabilityResult<()> {
        AsyncApiClient::upload_workspace_pack(self, checkout, replica, bytes)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: WorkspaceObjectTransport + ?Sized> WorkspaceObjectTransport for std::sync::Arc<T> {
    async fn workspace_object(
        &self,
        checkout: Uuid,
        replica: Uuid,
        id: &str,
    ) -> CapabilityResult<Option<Vec<u8>>> {
        (**self).workspace_object(checkout, replica, id).await
    }
    async fn upload_workspace_pack(
        &self,
        checkout: Uuid,
        replica: Uuid,
        bytes: Vec<u8>,
    ) -> CapabilityResult<()> {
        (**self)
            .upload_workspace_pack(checkout, replica, bytes)
            .await
    }
}
