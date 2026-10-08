//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use std::time::Duration;
use uuid::Uuid;

#[async_trait]
pub trait WorkspaceCheckoutClient: Send + Sync {
    async fn download_workspace_checkout(
        &self,
        checkout: Uuid,
        replica: Uuid,
        timeout: Duration,
    ) -> CapabilityResult<Vec<u8>>;
    async fn seal_workspace(
        &self,
        checkout: Uuid,
        replica: Uuid,
        revision_id: String,
        timeout: Duration,
    ) -> CapabilityResult<runinator_models::workspaces::WorkspaceReceipt>;
}

#[async_trait]
impl<L: ServiceLocator> WorkspaceCheckoutClient for AsyncApiClient<L> {
    async fn download_workspace_checkout(
        &self,
        checkout: Uuid,
        replica: Uuid,
        timeout: Duration,
    ) -> CapabilityResult<Vec<u8>> {
        AsyncApiClient::download_workspace_checkout(self, checkout, replica, timeout)
            .await
            .map_err(Into::into)
    }
    async fn seal_workspace(
        &self,
        checkout: Uuid,
        replica: Uuid,
        revision_id: String,
        timeout: Duration,
    ) -> CapabilityResult<runinator_models::workspaces::WorkspaceReceipt> {
        AsyncApiClient::seal_workspace(self, checkout, replica, revision_id, timeout)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: WorkspaceCheckoutClient + ?Sized> WorkspaceCheckoutClient for std::sync::Arc<T> {
    async fn download_workspace_checkout(
        &self,
        checkout: Uuid,
        replica: Uuid,
        timeout: Duration,
    ) -> CapabilityResult<Vec<u8>> {
        (**self)
            .download_workspace_checkout(checkout, replica, timeout)
            .await
    }
    async fn seal_workspace(
        &self,
        checkout: Uuid,
        replica: Uuid,
        revision_id: String,
        timeout: Duration,
    ) -> CapabilityResult<runinator_models::workspaces::WorkspaceReceipt> {
        (**self)
            .seal_workspace(checkout, replica, revision_id, timeout)
            .await
    }
}
