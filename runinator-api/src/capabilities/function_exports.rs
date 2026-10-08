//! Scoped control-plane access for execution clients.
use super::CapabilityResult;

use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use runinator_models::functions::FunctionInvocationTarget;
use uuid::Uuid;

#[async_trait]
pub trait FunctionExportResolver: Send + Sync {
    async fn resolve_function_export(
        &self,
        export_id: Uuid,
    ) -> CapabilityResult<FunctionInvocationTarget>;
}

#[async_trait]
impl<L: ServiceLocator> FunctionExportResolver for AsyncApiClient<L> {
    async fn resolve_function_export(
        &self,
        export_id: Uuid,
    ) -> CapabilityResult<FunctionInvocationTarget> {
        AsyncApiClient::resolve_function_export(self, export_id)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: FunctionExportResolver + ?Sized> FunctionExportResolver for std::sync::Arc<T> {
    async fn resolve_function_export(
        &self,
        export_id: Uuid,
    ) -> CapabilityResult<FunctionInvocationTarget> {
        (**self).resolve_function_export(export_id).await
    }
}
