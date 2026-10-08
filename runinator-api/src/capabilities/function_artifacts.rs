//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;

#[async_trait]
pub trait FunctionArtifactSource: Send + Sync {
    async fn download_function_artifact(&self, digest: &str) -> CapabilityResult<Vec<u8>>;
}

#[async_trait]
impl<L: ServiceLocator> FunctionArtifactSource for AsyncApiClient<L> {
    async fn download_function_artifact(&self, digest: &str) -> CapabilityResult<Vec<u8>> {
        AsyncApiClient::download_function_artifact(self, digest)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: FunctionArtifactSource + ?Sized> FunctionArtifactSource for std::sync::Arc<T> {
    async fn download_function_artifact(&self, digest: &str) -> CapabilityResult<Vec<u8>> {
        (**self).download_function_artifact(digest).await
    }
}
