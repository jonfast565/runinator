use super::*;
use runinator_models::{
    licensing::{LicenseClaims, LicenseStatus},
    operating_profile::RuntimePolicySnapshot,
};
#[path = "test_actions.rs"]
mod test_actions;
#[path = "test_policy.rs"]
mod test_policy;
use test_actions::TestActions;
use test_policy::TestPolicy;

fn fixture(
    profile: OperatingProfile,
) -> (
    Arc<ProfileTransitionCoordinator>,
    Arc<TestActions>,
    Arc<TestPolicy>,
) {
    let actions = Arc::new(TestActions::default());
    let policy = Arc::new(TestPolicy(Mutex::new(RuntimePolicySnapshot {
        profile,
        license: LicenseStatus::missing(),
        admissions_paused: false,
        transition: None,
    })));
    (
        Arc::new(ProfileTransitionCoordinator::new(
            actions.clone(),
            policy.clone(),
        )),
        actions,
        policy,
    )
}
fn request(target: OperatingProfile) -> ProfileTransitionRequest {
    ProfileTransitionRequest {
        target,
        admin_username: None,
        admin_password: None,
    }
}
fn install_team_license(policy: &TestPolicy) {
    policy.0.lock().unwrap().license = LicenseStatus {
        state: LicenseState::Valid,
        claims: Some(LicenseClaims {
            schema_version: 1,
            license_id: uuid::Uuid::new_v4(),
            customer: "test".into(),
            installation_id: uuid::Uuid::new_v4(),
            tier: LicenseTier::Team,
            limits: Default::default(),
            iat: 0,
            nbf: 0,
            exp: 2_000_000_000,
        }),
        expires_at: Some(Utc::now() + chrono::Duration::days(1)),
        grace_ends_at: None,
    };
}

#[tokio::test]
async fn concurrent_starts_accept_exactly_one_transition() {
    let (coordinator, _, policy) = fixture(OperatingProfile::Team);
    let (a, b) = tokio::join!(
        coordinator.start(request(OperatingProfile::Personal)),
        coordinator.start(request(OperatingProfile::Personal))
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert!(policy.snapshot().admissions_paused);
}

#[tokio::test]
async fn cancellation_while_count_is_blocked_prevents_finalization() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Team);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    actions.block_count.store(true, Ordering::SeqCst);
    let drain = {
        let coordinator = coordinator.clone();
        tokio::spawn(async move { coordinator.drain_once().await })
    };
    actions.count_entered.notified().await;
    coordinator.cancel().await.unwrap();
    actions.count_release.notify_one();
    drain.await.unwrap().unwrap();
    assert_eq!(
        policy.snapshot().transition.unwrap().state,
        ProfileTransitionState::Cancelled
    );
    assert!(!policy.snapshot().admissions_paused);
    assert_eq!(actions.revoked.load(Ordering::SeqCst), 0);
    assert_eq!(actions.disabled.load(Ordering::SeqCst), 0);
    assert_eq!(*actions.profile.lock().unwrap(), None);
}

#[tokio::test]
async fn failed_cancellation_keeps_admissions_paused_until_durable_outcome() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Team);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    actions.fail_write.store(true, Ordering::SeqCst);
    assert!(coordinator.cancel().await.is_err());
    assert!(policy.snapshot().admissions_paused);
    assert_eq!(
        policy.snapshot().transition.unwrap().state,
        ProfileTransitionState::Draining
    );
    actions.fail_write.store(false, Ordering::SeqCst);
    coordinator.cancel().await.unwrap();
}

#[tokio::test]
async fn successful_drain_revokes_then_switches_once() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Team);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    coordinator.drain_once().await.unwrap();
    coordinator.drain_once().await.unwrap();
    let snapshot = policy.snapshot();
    assert_eq!(snapshot.profile, OperatingProfile::Personal);
    assert!(!snapshot.admissions_paused);
    assert_eq!(
        snapshot.transition.unwrap().state,
        ProfileTransitionState::Succeeded
    );
    assert_eq!(actions.revoked.load(Ordering::SeqCst), 1);
    assert_eq!(actions.disabled.load(Ordering::SeqCst), 1);
    assert_eq!(
        *actions.profile.lock().unwrap(),
        Some(OperatingProfile::Personal)
    );
}

#[tokio::test]
async fn timeout_failure_and_shutdown_clear_pause_without_revocation() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Team);
    actions.active.store(1, Ordering::SeqCst);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    coordinator.deadline.lock().unwrap().as_mut().unwrap().1 = tokio::time::Instant::now();
    coordinator.drain_once().await.unwrap();
    assert_eq!(
        policy.snapshot().transition.unwrap().state,
        ProfileTransitionState::Failed
    );
    assert!(!policy.snapshot().admissions_paused);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    actions.fail_write.store(true, Ordering::SeqCst);
    assert!(coordinator.drain_once().await.is_err());
    assert!(!policy.snapshot().admissions_paused);
    actions.fail_write.store(false, Ordering::SeqCst);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    coordinator.shutdown().await;
    assert!(!policy.snapshot().admissions_paused);
    assert!(
        coordinator
            .start(request(OperatingProfile::Personal))
            .await
            .is_err()
    );
    assert_eq!(actions.revoked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn restart_marks_interrupted_transition_failed() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Team);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    let restarted = ProfileTransitionCoordinator::new(actions.clone(), policy.clone());
    restarted.recover().await.unwrap();
    assert_eq!(
        actions.transition.lock().unwrap().as_ref().unwrap().state,
        ProfileTransitionState::Failed
    );
    assert_eq!(policy.snapshot().profile, OperatingProfile::Team);
    assert!(!policy.snapshot().admissions_paused);
}

#[tokio::test]
async fn team_activation_enforces_license_and_creates_first_admin() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Personal);
    assert!(
        !coordinator
            .preflight(OperatingProfile::Team)
            .await
            .unwrap()
            .ready
    );
    assert!(matches!(
        coordinator.start(request(OperatingProfile::Team)).await,
        Err(Error::License(_))
    ));
    install_team_license(&policy);
    assert!(matches!(
        coordinator.start(request(OperatingProfile::Team)).await,
        Err(Error::Invalid(_))
    ));
    let mut activation = request(OperatingProfile::Team);
    activation.admin_username = Some("owner".into());
    activation.admin_password = Some("strong-enough-password".into());
    coordinator.start(activation).await.unwrap();
    assert_eq!(actions.users.load(Ordering::SeqCst), 1);
    assert!(runinator_auth::verify_password(
        "strong-enough-password",
        actions.admin_hash.lock().unwrap().as_ref().unwrap()
    ));
    assert_eq!(policy.snapshot().profile, OperatingProfile::Team);
    assert!(matches!(
        coordinator
            .start(request(OperatingProfile::Distributed))
            .await,
        Err(Error::Conflict(_))
    ));
}

#[tokio::test]
async fn supervised_loop_exits_after_shutdown_during_a_blocked_count() {
    let (coordinator, actions, policy) = fixture(OperatingProfile::Team);
    coordinator
        .start(request(OperatingProfile::Personal))
        .await
        .unwrap();
    actions.block_count.store(true, Ordering::SeqCst);
    let task = tokio::spawn(coordinator.clone().run(Arc::new(Notify::new())));
    actions.count_entered.notified().await;
    coordinator.shutdown().await;
    actions.count_release.notify_one();
    tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
    assert!(!policy.snapshot().admissions_paused);
    assert_eq!(
        policy.snapshot().transition.unwrap().state,
        ProfileTransitionState::Failed
    );
    assert_eq!(actions.revoked.load(Ordering::SeqCst), 0);
}
