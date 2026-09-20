use super::*;
use chrono::{Duration, Utc};
use runinator_models::licensing::{LicenseLimits, LicenseTier};
use uuid::Uuid;

fn licensed_status(expires_at: chrono::DateTime<Utc>) -> LicenseStatus {
    LicenseStatus {
        state: LicenseState::Valid,
        claims: Some(runinator_models::licensing::LicenseClaims {
            schema_version: 1,
            license_id: Uuid::new_v4(),
            customer: "test".into(),
            installation_id: Uuid::new_v4(),
            tier: LicenseTier::Team,
            limits: LicenseLimits::default(),
            iat: Utc::now().timestamp(),
            nbf: Utc::now().timestamp(),
            exp: expires_at.timestamp(),
        }),
        expires_at: Some(expires_at),
        grace_ends_at: Some(expires_at + Duration::days(14)),
    }
}

#[test]
fn profile_changes_are_visible_without_rebuilding_the_policy() {
    let policy = RuntimePolicy::new(OperatingProfile::Personal, LicenseStatus::personal());
    assert!(!policy.authentication_required());
    policy.set_profile(OperatingProfile::Team);
    policy.set_license(licensed_status(Utc::now() + Duration::days(1)));
    assert!(policy.authentication_required());
    assert!(policy.paid_mutations_allowed());
}

#[tokio::test]
async fn profile_changes_notify_edge_subscribers() {
    let policy = RuntimePolicy::new(OperatingProfile::Personal, LicenseStatus::personal());
    let mut profiles = policy.subscribe_profile();

    policy.set_profile(OperatingProfile::Team);

    profiles.changed().await.unwrap();
    assert_eq!(*profiles.borrow_and_update(), OperatingProfile::Team);
}

#[test]
fn expiry_is_recomputed_from_wall_clock() {
    let policy = RuntimePolicy::new(
        OperatingProfile::Team,
        licensed_status(Utc::now() - Duration::days(15)),
    );
    assert_eq!(policy.snapshot().license.state, LicenseState::Restricted);
    assert!(!policy.paid_mutations_allowed());
    assert!(
        policy
            .system_profile()
            .capability_availability
            .iter()
            .filter(|availability| OperatingProfile::Team.supports(availability.capability))
            .all(|availability| availability.state
                == runinator_models::operating_profile::CapabilityState::LicenseRequired)
    );
}
