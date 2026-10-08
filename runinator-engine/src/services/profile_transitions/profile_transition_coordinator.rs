use super::{
    ProfilePolicyPort, ProfileTransitionActions, ProfileTransitionError as Error,
    ProfileTransitionOutcome as Outcome,
};
use chrono::Utc;
use runinator_models::{
    licensing::{LicenseState, LicenseTier},
    operating_profile::{
        OperatingProfile, ProfileTransition, ProfileTransitionPreflight, ProfileTransitionRequest,
        ProfileTransitionState,
    },
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Notify, Semaphore};

/// one coordinator per hosted control plane; its host supervises `run`.
pub struct ProfileTransitionCoordinator {
    operations: Arc<dyn ProfileTransitionActions>,
    policy: Arc<dyn ProfilePolicyPort>,
    gate: Semaphore,
    changed: Notify,
    stopping: AtomicBool,
    deadline: Mutex<Option<(uuid::Uuid, tokio::time::Instant)>>,
}

impl ProfileTransitionCoordinator {
    pub fn new(
        operations: Arc<dyn ProfileTransitionActions>,
        policy: Arc<dyn ProfilePolicyPort>,
    ) -> Self {
        Self {
            operations,
            policy,
            gate: Semaphore::new(1),
            changed: Notify::new(),
            stopping: AtomicBool::new(false),
            deadline: Mutex::new(None),
        }
    }

    pub async fn recover(&self) -> Result<(), Error> {
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|error| Error::Storage(Box::new(error)))?;
        let Some(mut transition) = self.operations.load_transition().await? else {
            return Ok(());
        };
        let profile = self.policy.snapshot().profile;
        if !transition.state.is_terminal() {
            transition.state = ProfileTransitionState::Failed;
            transition.message = Some(format!(
                "the previous transition was interrupted; {} resumed safely",
                profile.as_str()
            ));
            self.operations.persist_transition(&transition).await?;
        }
        self.policy.publish(profile, false, Some(transition));
        Ok(())
    }

    pub async fn preflight(
        &self,
        target: OperatingProfile,
    ) -> Result<ProfileTransitionPreflight, Error> {
        let snapshot = self.policy.snapshot();
        let mut preflight = self.operations.preflight(snapshot.profile, target).await?;
        if target == OperatingProfile::Team && !team_licensed(&snapshot.license) {
            preflight.ready = false;
            preflight
                .blockers
                .push("import a valid Team or Enterprise license first".into());
        }
        Ok(preflight)
    }

    pub async fn start(&self, request: ProfileTransitionRequest) -> Result<Outcome, Error> {
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|error| Error::Storage(Box::new(error)))?;
        if self.stopping.load(Ordering::Acquire) {
            return Err(Error::Conflict("the control plane is shutting down"));
        }
        let snapshot = self.policy.snapshot();
        if snapshot.profile == request.target {
            return Ok(Outcome::Active(snapshot.profile));
        }
        if snapshot.profile == OperatingProfile::Distributed
            || request.target == OperatingProfile::Distributed
        {
            return Err(Error::Conflict(
                "distributed is a deployment topology and cannot be entered or left at runtime",
            ));
        }
        if snapshot
            .transition
            .is_some_and(|transition| !transition.state.is_terminal())
        {
            return Err(Error::Conflict("a profile transition is already running"));
        }
        if request.target == OperatingProfile::Team {
            return self.enter_team(request).await;
        }
        let transition = ProfileTransition {
            id: uuid::Uuid::now_v7(),
            source: snapshot.profile,
            target: request.target,
            state: ProfileTransitionState::Draining,
            started_at: Utc::now(),
            blocker_count: 0,
            message: Some("waiting for active workflow runs to finish".into()),
        };
        self.operations.persist_transition(&transition).await?;
        *self
            .deadline
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some((
            transition.id,
            tokio::time::Instant::now() + Duration::from_secs(30 * 60),
        ));
        self.policy
            .publish(snapshot.profile, true, Some(transition.clone()));
        self.changed.notify_one();
        Ok(Outcome::Draining(transition))
    }

    async fn enter_team(&self, request: ProfileTransitionRequest) -> Result<Outcome, Error> {
        let snapshot = self.policy.snapshot();
        if !matches!(
            snapshot.license.state,
            LicenseState::Valid | LicenseState::Grace
        ) {
            return Err(Error::License("a valid Team license is required"));
        }
        let Some(claims) = snapshot.license.claims else {
            return Err(Error::License("license claims are unavailable"));
        };
        if !runinator_license::tier_authorizes(claims.tier, LicenseTier::Team) {
            return Err(Error::License("license does not authorize Team"));
        }
        if self.operations.user_count().await? == 0 {
            let (Some(username), Some(password)) = (request.admin_username, request.admin_password)
            else {
                return Err(Error::Invalid(
                    "admin_username and admin_password are required for the first Team activation"
                        .into(),
                ));
            };
            let hash =
                tokio::task::spawn_blocking(move || runinator_auth::hash_password(&password))
                    .await
                    .map_err(|error| Error::Storage(Box::new(error)))?
                    .map_err(Error::Invalid)?;
            self.operations
                .create_platform_admin(username, hash)
                .await?;
        }
        let mut transition = ProfileTransition {
            id: uuid::Uuid::now_v7(),
            source: snapshot.profile,
            target: OperatingProfile::Team,
            state: ProfileTransitionState::Requested,
            started_at: Utc::now(),
            blocker_count: 0,
            message: Some("preparing shared access".into()),
        };
        self.operations.persist_transition(&transition).await?;
        self.policy
            .publish(snapshot.profile, false, Some(transition.clone()));
        transition.state = ProfileTransitionState::ReconfiguringEdge;
        transition.message = Some("enabling authenticated shared access".into());
        if let Err(error) = self.operations.persist_transition(&transition).await {
            self.fail(snapshot.profile, transition, error.to_string())
                .await;
            return Err(error.into());
        }
        self.policy
            .publish(snapshot.profile, false, Some(transition.clone()));
        if let Err(error) = self
            .operations
            .persist_profile(OperatingProfile::Team)
            .await
        {
            self.fail(snapshot.profile, transition, error.to_string())
                .await;
            return Err(error.into());
        }
        transition.state = ProfileTransitionState::Succeeded;
        transition.message = Some("Team is active; sign in with an administrator account".into());
        if let Err(error) = self.operations.persist_transition(&transition).await {
            self.fail(OperatingProfile::Team, transition, error.to_string())
                .await;
            return Err(error.into());
        }
        self.policy
            .publish(OperatingProfile::Team, false, Some(transition));
        Ok(Outcome::Active(OperatingProfile::Team))
    }

    pub async fn cancel(&self) -> Result<ProfileTransition, Error> {
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|error| Error::Storage(Box::new(error)))?;
        let snapshot = self.policy.snapshot();
        let Some(mut transition) = snapshot.transition else {
            return Err(Error::NotFound);
        };
        if transition.state != ProfileTransitionState::Draining {
            return Err(Error::Conflict("the profile transition is not cancellable"));
        }
        transition.state = ProfileTransitionState::Cancelled;
        transition.message = Some("cancelled by an operator".into());
        self.operations.persist_transition(&transition).await?;
        self.policy
            .publish(snapshot.profile, false, Some(transition.clone()));
        self.changed.notify_one();
        Ok(transition)
    }

    pub async fn run(self: Arc<Self>, shutdown: Arc<Notify>) {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        while !self.stopping.load(Ordering::Acquire) {
            tokio::select! {
                biased;
                _ = shutdown.notified() => { self.shutdown().await; return; }
                _ = self.changed.notified() => {},
                _ = ticker.tick() => {},
            }
            if let Err(error) = self.drain_once().await {
                tracing::warn!(%error, "profile drain failed");
            }
        }
    }

    pub async fn shutdown(&self) {
        self.stopping.store(true, Ordering::Release);
        self.changed.notify_one();
        let Ok(_permit) = self.gate.acquire().await else {
            return;
        };
        let snapshot = self.policy.snapshot();
        if let Some(transition) = snapshot
            .transition
            .filter(|transition| !transition.state.is_terminal())
        {
            self.fail(
                snapshot.profile,
                transition,
                "the control plane shut down during the transition".into(),
            )
            .await;
        }
    }

    async fn drain_once(&self) -> Result<(), Error> {
        let snapshot = self.policy.snapshot();
        let Some(mut transition) = snapshot
            .transition
            .filter(|transition| transition.state == ProfileTransitionState::Draining)
        else {
            return Ok(());
        };
        // counting can block; cancellation remains available and is rechecked before finalization.
        let active = self.operations.active_run_count().await;
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|error| Error::Storage(Box::new(error)))?;
        let current = self.policy.snapshot();
        if self.stopping.load(Ordering::Acquire)
            || !current.transition.is_some_and(|value| {
                value.id == transition.id && value.state == ProfileTransitionState::Draining
            })
        {
            return Ok(());
        }
        let active = match active {
            Ok(count) => count,
            Err(error) => {
                self.fail(current.profile, transition, error.to_string())
                    .await;
                return Err(error.into());
            }
        };
        transition.blocker_count = active;
        if active > 0 {
            let expired = self
                .deadline
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .is_some_and(|(id, deadline)| {
                    id == transition.id && tokio::time::Instant::now() >= deadline
                });
            if expired {
                self.fail(
                    current.profile,
                    transition,
                    format!("timed out waiting for {active} active workflow runs"),
                )
                .await;
                return Ok(());
            }
            if let Err(error) = self.operations.persist_transition(&transition).await {
                self.fail(current.profile, transition, error.to_string())
                    .await;
                return Err(error.into());
            }
            self.policy.publish(current.profile, true, Some(transition));
            return Ok(());
        }
        transition.state = ProfileTransitionState::ReconfiguringEdge;
        transition.message = Some("returning the control surface to local-only access".into());
        if let Err(error) = self.operations.persist_transition(&transition).await {
            self.fail(current.profile, transition, error.to_string())
                .await;
            return Err(error.into());
        }
        self.policy
            .publish(current.profile, true, Some(transition.clone()));
        let result = async {
            self.operations.revoke_all_sessions().await?;
            let disabled = self.operations.disable_remote_agents().await?;
            self.operations
                .persist_profile(OperatingProfile::Personal)
                .await?;
            Ok::<_, runinator_platform::errors::SendableError>(disabled)
        }
        .await;
        let disabled = match result {
            Ok(count) => count,
            Err(error) => {
                self.fail(current.profile, transition, error.to_string())
                    .await;
                return Err(error.into());
            }
        };
        transition.state = ProfileTransitionState::Succeeded;
        transition.message = Some(format!(
            "local mode is active; collaborative data is retained and {disabled} remote agent(s) were disconnected"
        ));
        if let Err(error) = self.operations.persist_transition(&transition).await {
            self.fail(OperatingProfile::Personal, transition, error.to_string())
                .await;
            return Err(error.into());
        }
        self.policy
            .publish(OperatingProfile::Personal, false, Some(transition));
        Ok(())
    }

    async fn fail(
        &self,
        profile: OperatingProfile,
        mut transition: ProfileTransition,
        message: String,
    ) {
        transition.state = ProfileTransitionState::Failed;
        transition.message = Some(message);
        if let Err(error) = self.operations.persist_transition(&transition).await {
            tracing::error!(%error, transition_id = %transition.id, "could not persist failed profile transition");
        }
        self.policy.publish(profile, false, Some(transition));
    }
}

fn team_licensed(license: &runinator_models::licensing::LicenseStatus) -> bool {
    matches!(license.state, LicenseState::Valid | LicenseState::Grace)
        && license.claims.as_ref().is_some_and(|claims| {
            runinator_license::tier_authorizes(claims.tier, LicenseTier::Team)
        })
}

#[cfg(test)]
mod profile_transition_coordinator_tests;
