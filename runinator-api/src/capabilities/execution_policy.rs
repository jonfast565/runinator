use async_trait::async_trait;
use runinator_models::packages::PackageExecutionPolicy;

use super::CapabilityResult;
use crate::{AsyncApiClient, ServiceLocator};

/// authenticated installation policy required before executable package work.
#[async_trait]
pub trait ExecutionPolicySource: Send + Sync {
    async fn package_execution_policy(&self) -> CapabilityResult<PackageExecutionPolicy>;
}

#[async_trait]
impl<L: ServiceLocator> ExecutionPolicySource for AsyncApiClient<L> {
    async fn package_execution_policy(&self) -> CapabilityResult<PackageExecutionPolicy> {
        let profile = self
            .fetch_system_profile()
            .await
            .map_err(super::CapabilityError::from)?;
        // the projection may tighten a profile, but cannot loosen distributed isolation.
        Ok(match profile.profile.package_execution_policy() {
            PackageExecutionPolicy::ContainerOnly => PackageExecutionPolicy::ContainerOnly,
            PackageExecutionPolicy::AllowHost => profile.execution_policy,
        })
    }
}

#[async_trait]
impl<T: ExecutionPolicySource + ?Sized> ExecutionPolicySource for std::sync::Arc<T> {
    async fn package_execution_policy(&self) -> CapabilityResult<PackageExecutionPolicy> {
        (**self).package_execution_policy().await
    }
}
