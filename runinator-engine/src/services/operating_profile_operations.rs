use std::sync::Arc;

use runinator_models::{
    auth::User, errors::SendableError, operating_profile::OperatingProfile, rbac::PlatformRole,
};
use runinator_store::DatabaseImpl;

/// Coordinates durable state changes at the Personal and Team trust boundary.
pub struct OperatingProfileOperations<T> {
    store: Arc<T>,
}

impl<T: DatabaseImpl> OperatingProfileOperations<T> {
    pub fn new(store: Arc<T>) -> Self {
        Self { store }
    }

    pub async fn user_count(&self) -> Result<i64, SendableError> {
        self.store.count_users().await
    }

    pub async fn create_platform_admin(
        &self,
        username: String,
        password_hash: String,
    ) -> Result<User, SendableError> {
        self.store
            .create_user_with_platform_role(
                username,
                None,
                Some(password_hash),
                Some(PlatformRole::Admin),
                None,
            )
            .await
    }

    pub async fn active_run_count(&self) -> Result<usize, SendableError> {
        Ok(self
            .store
            .fetch_recent_workflow_runs(10_000)
            .await?
            .into_iter()
            .filter(|run| run.status.is_active())
            .count())
    }

    pub async fn persist_profile(&self, profile: OperatingProfile) -> Result<(), SendableError> {
        crate::settings::save_operating_profile_state(self.store.as_ref(), profile, true)
            .await
            .map(|_| ())
    }

    pub async fn revoke_all_sessions(&self) -> Result<(), SendableError> {
        for user in self.store.list_users().await? {
            if let Some(id) = user.id {
                self.store.revoke_user_sessions(id).await?;
            }
        }
        Ok(())
    }
}
