//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::ArtifactContentResponse;
use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait ArtifactContentUploader: Send + Sync {
    async fn upload_artifact_content(
        &self,
        run_id: Uuid,
        name: &str,
        mime_type: &str,
        bytes: Vec<u8>,
    ) -> CapabilityResult<ArtifactContentResponse>;
}

#[async_trait]
impl<L: ServiceLocator> ArtifactContentUploader for AsyncApiClient<L> {
    async fn upload_artifact_content(
        &self,
        run_id: Uuid,
        name: &str,
        mime_type: &str,
        bytes: Vec<u8>,
    ) -> CapabilityResult<ArtifactContentResponse> {
        AsyncApiClient::upload_artifact_content(self, run_id, name, mime_type, bytes)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: ArtifactContentUploader + ?Sized> ArtifactContentUploader for std::sync::Arc<T> {
    async fn upload_artifact_content(
        &self,
        run_id: Uuid,
        name: &str,
        mime_type: &str,
        bytes: Vec<u8>,
    ) -> CapabilityResult<ArtifactContentResponse> {
        (**self)
            .upload_artifact_content(run_id, name, mime_type, bytes)
            .await
    }
}
