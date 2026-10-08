use std::sync::Arc;

use runinator_models::auth::AuthContext;
use runinator_models::auth::User;
use runinator_models::operating_profile::OperatingProfile;
use runinator_models::operating_profile::ProfileTransition;
use runinator_models::operating_profile::ProfileTransitionPreflight;
use runinator_models::rbac::PlatformRole;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{
        AuthStore, ExecutionProfileStore, OrgStore, RbacStore, ReplicaStore, RunStore, SettingStore,
    },
};

use super::ReplicaRegistry;
use runinator_secrets::secret_cipher::SecretCipher;

/// Coordinates durable state changes at the Personal and Team trust boundary.
pub struct OperatingProfileOperations<T> {
    store: Arc<T>,
    cipher: SecretCipher,
}

impl<T> OperatingProfileOperations<T> {
    pub fn new(store: Arc<T>) -> Self {
        Self {
            store,
            cipher: SecretCipher::process_default(),
        }
    }
    pub fn with_cipher(mut self, cipher: SecretCipher) -> Self {
        self.cipher = cipher;
        self
    }
}

impl<T: AuthStore> OperatingProfileOperations<T> {
    pub async fn user_count(&self) -> Result<i64, SendableError> {
        self.store.count_users().await
    }
}

impl<T: AuthStore> OperatingProfileOperations<T> {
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
}

impl<T: RunStore> OperatingProfileOperations<T> {
    pub async fn active_run_count(&self) -> Result<usize, SendableError> {
        usize::try_from(self.store.count_active_workflow_runs().await?)
            .map_err(|error| Box::new(error) as SendableError)
    }
}

impl<T: SettingStore> OperatingProfileOperations<T> {
    pub async fn persist_profile(&self, profile: OperatingProfile) -> Result<(), SendableError> {
        crate::settings::save_operating_profile_state_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            profile,
            true,
        )
        .await
        .map(|_| ())
    }
}

impl<T: AuthStore> OperatingProfileOperations<T> {
    pub async fn revoke_all_sessions(&self) -> Result<(), SendableError> {
        for user in self.store.list_users().await? {
            if let Some(id) = user.id {
                self.store.revoke_user_sessions(id).await?;
            }
        }
        Ok(())
    }
}

impl<T: AuthStore + RbacStore + ReplicaStore + EngineStore> OperatingProfileOperations<T> {
    pub async fn disable_remote_agents(&self) -> Result<usize, SendableError> {
        let registry = ReplicaRegistry::new(self.store.clone());
        let actor = AuthContext::local_owner();
        let accounts = self.store.list_service_accounts().await?;
        let mut disabled = 0;
        for account in accounts
            .into_iter()
            .filter(|account| account.name.starts_with("agent:") && !account.disabled)
        {
            if registry
                .invalidate_machine(account.id, &actor)
                .await?
                .is_some()
            {
                disabled += 1;
            }
        }
        Ok(disabled)
    }
}

impl<T: SettingStore> OperatingProfileOperations<T> {
    pub async fn persist_transition(
        &self,
        transition: &ProfileTransition,
    ) -> Result<(), SendableError> {
        crate::settings::save_profile_transition_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            transition,
        )
        .await
    }
}

impl<T: RunStore + AuthStore + RbacStore + OrgStore + ExecutionProfileStore>
    OperatingProfileOperations<T>
{
    pub async fn preflight(
        &self,
        source: OperatingProfile,
        target: OperatingProfile,
    ) -> Result<ProfileTransitionPreflight, SendableError> {
        let active_runs = self.active_run_count().await?;
        let users = self.store.list_users().await?.len();
        let organizations = self.store.list_orgs().await?.len();
        let execution_profiles = self.store.list_execution_profiles(None).await?.len();
        let remote_agents = self
            .store
            .list_service_accounts()
            .await?
            .into_iter()
            .filter(|account| account.name.starts_with("agent:"))
            .count();
        let mut effects = Vec::new();
        if target == OperatingProfile::Personal {
            effects.extend([
                "new work pauses until active runs finish".into(),
                "collaborative sessions are signed out".into(),
                "users, organizations, execution profiles, and remote-agent records remain dormant"
                    .into(),
                "the API returns to local-only access".into(),
            ]);
        } else if target == OperatingProfile::Team {
            effects.extend([
                "authentication becomes required".into(),
                "the API becomes available to the configured network interface".into(),
            ]);
        }
        let mut blockers = Vec::new();
        if matches!(source, OperatingProfile::Distributed)
            || matches!(target, OperatingProfile::Distributed)
        {
            blockers.push(
                "Distributed is selected at process startup and cannot be switched live".into(),
            );
        }
        Ok(ProfileTransitionPreflight {
            source,
            target,
            ready: blockers.is_empty(),
            active_runs,
            users,
            organizations,
            execution_profiles,
            remote_agents,
            effects,
            blockers,
        })
    }
}

#[async_trait::async_trait]
impl<
    T: EngineStore
        + AuthStore
        + RbacStore
        + ReplicaStore
        + RunStore
        + SettingStore
        + OrgStore
        + ExecutionProfileStore,
> super::ProfileTransitionActions for OperatingProfileOperations<T>
{
    async fn load_transition(&self) -> Result<Option<ProfileTransition>, SendableError> {
        crate::settings::load_profile_transition_with_cipher(&self.cipher, self.store.as_ref())
            .await
    }
    async fn user_count(&self) -> Result<i64, SendableError> {
        Self::user_count(self).await
    }
    async fn create_platform_admin(
        &self,
        username: String,
        password_hash: String,
    ) -> Result<User, SendableError> {
        Self::create_platform_admin(self, username, password_hash).await
    }
    async fn active_run_count(&self) -> Result<usize, SendableError> {
        Self::active_run_count(self).await
    }
    async fn persist_profile(&self, profile: OperatingProfile) -> Result<(), SendableError> {
        Self::persist_profile(self, profile).await
    }
    async fn revoke_all_sessions(&self) -> Result<(), SendableError> {
        Self::revoke_all_sessions(self).await
    }
    async fn disable_remote_agents(&self) -> Result<usize, SendableError> {
        Self::disable_remote_agents(self).await
    }
    async fn persist_transition(
        &self,
        transition: &ProfileTransition,
    ) -> Result<(), SendableError> {
        Self::persist_transition(self, transition).await
    }
    async fn preflight(
        &self,
        source: OperatingProfile,
        target: OperatingProfile,
    ) -> Result<ProfileTransitionPreflight, SendableError> {
        Self::preflight(self, source, target).await
    }
}
