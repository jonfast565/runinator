use runinator_models::{
    auth::User,
    operating_profile::{OperatingProfile, ProfileTransition, ProfileTransitionPreflight},
};
use runinator_platform::errors::SendableError;

/// durable actions needed by the profile lifecycle, implemented by focused store operations.
#[async_trait::async_trait]
pub trait ProfileTransitionActions: Send + Sync {
    async fn load_transition(&self) -> Result<Option<ProfileTransition>, SendableError>;
    async fn user_count(&self) -> Result<i64, SendableError>;
    async fn create_platform_admin(
        &self,
        username: String,
        password_hash: String,
    ) -> Result<User, SendableError>;
    async fn active_run_count(&self) -> Result<usize, SendableError>;
    async fn persist_profile(&self, profile: OperatingProfile) -> Result<(), SendableError>;
    async fn revoke_all_sessions(&self) -> Result<(), SendableError>;
    async fn disable_remote_agents(&self) -> Result<usize, SendableError>;
    async fn persist_transition(&self, transition: &ProfileTransition)
    -> Result<(), SendableError>;
    async fn preflight(
        &self,
        source: OperatingProfile,
        target: OperatingProfile,
    ) -> Result<ProfileTransitionPreflight, SendableError>;
}
