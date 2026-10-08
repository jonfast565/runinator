use super::*;
use runinator_models::auth::User;
use runinator_platform::errors::SendableError;
use std::sync::atomic::AtomicUsize;

#[derive(Default)]
pub(super) struct TestActions {
    pub active: AtomicUsize,
    pub revoked: AtomicUsize,
    pub disabled: AtomicUsize,
    pub users: AtomicUsize,
    pub fail_write: AtomicBool,
    pub block_count: AtomicBool,
    pub count_entered: Notify,
    pub count_release: Notify,
    pub transition: Mutex<Option<ProfileTransition>>,
    pub profile: Mutex<Option<OperatingProfile>>,
    pub admin_hash: Mutex<Option<String>>,
}

#[async_trait::async_trait]
impl ProfileTransitionActions for TestActions {
    async fn load_transition(&self) -> Result<Option<ProfileTransition>, SendableError> {
        Ok(self.transition.lock().unwrap().clone())
    }
    async fn user_count(&self) -> Result<i64, SendableError> {
        Ok(self.users.load(Ordering::SeqCst) as i64)
    }
    async fn create_platform_admin(
        &self,
        username: String,
        password_hash: String,
    ) -> Result<User, SendableError> {
        *self.admin_hash.lock().unwrap() = Some(password_hash);
        self.users.fetch_add(1, Ordering::SeqCst);
        Ok(User {
            id: Some(uuid::Uuid::new_v4()),
            username,
            email: None,
            disabled: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }
    async fn active_run_count(&self) -> Result<usize, SendableError> {
        if self.block_count.load(Ordering::SeqCst) {
            self.count_entered.notify_one();
            self.count_release.notified().await;
        }
        Ok(self.active.load(Ordering::SeqCst))
    }
    async fn persist_profile(&self, profile: OperatingProfile) -> Result<(), SendableError> {
        *self.profile.lock().unwrap() = Some(profile);
        Ok(())
    }
    async fn revoke_all_sessions(&self) -> Result<(), SendableError> {
        self.revoked.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn disable_remote_agents(&self) -> Result<usize, SendableError> {
        self.disabled.fetch_add(1, Ordering::SeqCst);
        Ok(1)
    }
    async fn persist_transition(
        &self,
        transition: &ProfileTransition,
    ) -> Result<(), SendableError> {
        if self.fail_write.load(Ordering::SeqCst) {
            return Err(
                crate::errors::PROFILE_TRANSITION_FAILED.error("injected persistence failure")
            );
        }
        *self.transition.lock().unwrap() = Some(transition.clone());
        Ok(())
    }
    async fn preflight(
        &self,
        source: OperatingProfile,
        target: OperatingProfile,
    ) -> Result<ProfileTransitionPreflight, SendableError> {
        Ok(ProfileTransitionPreflight {
            source,
            target,
            ready: true,
            active_runs: self.active.load(Ordering::SeqCst),
            users: self.users.load(Ordering::SeqCst),
            organizations: 0,
            execution_profiles: 0,
            remote_agents: 0,
            effects: vec![],
            blockers: vec![],
        })
    }
}
