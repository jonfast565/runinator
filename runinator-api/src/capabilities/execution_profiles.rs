//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use runinator_models::execution_profiles::ExecutionProfile;
use uuid::Uuid;

#[async_trait]
pub trait ExecutionProfileSource: Send + Sync {
    async fn resolve_execution_profile_for_run(
        &self,
        name: &str,
        run_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile>;
    async fn fetch_execution_profile_for_run(
        &self,
        id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile>;
    async fn fetch_execution_profile_for_adapter_dispatch(
        &self,
        id: Uuid,
        dispatch_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile>;
    async fn download_execution_profile_for_run(
        &self,
        id: Uuid,
        revision: i64,
        run_id: Uuid,
    ) -> CapabilityResult<Vec<u8>>;
    async fn download_execution_profile_for_adapter_dispatch(
        &self,
        id: Uuid,
        revision: i64,
        dispatch_id: Uuid,
    ) -> CapabilityResult<Vec<u8>>;
}

#[async_trait]
impl<L: ServiceLocator> ExecutionProfileSource for AsyncApiClient<L> {
    async fn resolve_execution_profile_for_run(
        &self,
        name: &str,
        run_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile> {
        AsyncApiClient::resolve_execution_profile_for_run(self, name, run_id)
            .await
            .map_err(Into::into)
    }
    async fn fetch_execution_profile_for_run(
        &self,
        id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile> {
        AsyncApiClient::fetch_execution_profile_for_run(self, id, run_id)
            .await
            .map_err(Into::into)
    }
    async fn fetch_execution_profile_for_adapter_dispatch(
        &self,
        id: Uuid,
        dispatch_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile> {
        AsyncApiClient::fetch_execution_profile_for_adapter_dispatch(self, id, dispatch_id)
            .await
            .map_err(Into::into)
    }
    async fn download_execution_profile_for_run(
        &self,
        id: Uuid,
        revision: i64,
        run_id: Uuid,
    ) -> CapabilityResult<Vec<u8>> {
        AsyncApiClient::download_execution_profile_for_run(self, id, revision, run_id)
            .await
            .map_err(Into::into)
    }
    async fn download_execution_profile_for_adapter_dispatch(
        &self,
        id: Uuid,
        revision: i64,
        dispatch_id: Uuid,
    ) -> CapabilityResult<Vec<u8>> {
        AsyncApiClient::download_execution_profile_for_adapter_dispatch(
            self,
            id,
            revision,
            dispatch_id,
        )
        .await
        .map_err(Into::into)
    }
}

#[async_trait]
impl<T: ExecutionProfileSource + ?Sized> ExecutionProfileSource for std::sync::Arc<T> {
    async fn resolve_execution_profile_for_run(
        &self,
        name: &str,
        run_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile> {
        (**self)
            .resolve_execution_profile_for_run(name, run_id)
            .await
    }
    async fn fetch_execution_profile_for_run(
        &self,
        id: Uuid,
        run_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile> {
        (**self).fetch_execution_profile_for_run(id, run_id).await
    }
    async fn fetch_execution_profile_for_adapter_dispatch(
        &self,
        id: Uuid,
        dispatch_id: Uuid,
    ) -> CapabilityResult<ExecutionProfile> {
        (**self)
            .fetch_execution_profile_for_adapter_dispatch(id, dispatch_id)
            .await
    }
    async fn download_execution_profile_for_run(
        &self,
        id: Uuid,
        revision: i64,
        run_id: Uuid,
    ) -> CapabilityResult<Vec<u8>> {
        (**self)
            .download_execution_profile_for_run(id, revision, run_id)
            .await
    }
    async fn download_execution_profile_for_adapter_dispatch(
        &self,
        id: Uuid,
        revision: i64,
        dispatch_id: Uuid,
    ) -> CapabilityResult<Vec<u8>> {
        (**self)
            .download_execution_profile_for_adapter_dispatch(id, revision, dispatch_id)
            .await
    }
}
