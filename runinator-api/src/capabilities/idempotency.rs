use super::CapabilityResult;
use crate::{AsyncApiClient, ServiceLocator};
use async_trait::async_trait;
use runinator_models::{orchestration::IdempotencyClaim, value::Value};
use uuid::Uuid;

#[async_trait]
pub trait IdempotencyClient: Send + Sync {
    async fn claim_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
        lease_seconds: i64,
    ) -> CapabilityResult<IdempotencyClaim>;
    async fn complete_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
        result: Value,
    ) -> CapabilityResult<bool>;
    async fn release_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
    ) -> CapabilityResult<bool>;
}

#[async_trait]
impl<L: ServiceLocator> IdempotencyClient for AsyncApiClient<L> {
    async fn claim_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
        lease_seconds: i64,
    ) -> CapabilityResult<IdempotencyClaim> {
        AsyncApiClient::claim_idempotency_key(
            self,
            key,
            owner_effect_id,
            consumer_run_id,
            lease_seconds,
        )
        .await
        .map_err(Into::into)
    }
    async fn complete_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
        result: Value,
    ) -> CapabilityResult<bool> {
        AsyncApiClient::complete_idempotency_key(
            self,
            key,
            owner_effect_id,
            consumer_run_id,
            result,
        )
        .await
        .map_err(Into::into)
    }
    async fn release_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
    ) -> CapabilityResult<bool> {
        AsyncApiClient::release_idempotency_key(self, key, owner_effect_id, consumer_run_id)
            .await
            .map_err(Into::into)
    }
}

#[async_trait]
impl<T: IdempotencyClient + ?Sized> IdempotencyClient for std::sync::Arc<T> {
    async fn claim_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
        lease_seconds: i64,
    ) -> CapabilityResult<IdempotencyClaim> {
        (**self)
            .claim_idempotency_key(key, owner_effect_id, consumer_run_id, lease_seconds)
            .await
    }
    async fn complete_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
        result: Value,
    ) -> CapabilityResult<bool> {
        (**self)
            .complete_idempotency_key(key, owner_effect_id, consumer_run_id, result)
            .await
    }
    async fn release_idempotency_key(
        &self,
        key: &str,
        owner_effect_id: Uuid,
        consumer_run_id: Uuid,
    ) -> CapabilityResult<bool> {
        (**self)
            .release_idempotency_key(key, owner_effect_id, consumer_run_id)
            .await
    }
}
