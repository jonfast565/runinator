//! operating profile capability boundaries.

use super::*;

#[test]
fn personal_exposes_no_collaboration_or_fleet_capabilities() {
    assert!(OperatingProfile::Personal.capabilities().is_empty());
    assert!(!OperatingProfile::Personal.authentication_required());
}

#[test]
fn team_exposes_collaboration_without_distributed_services() {
    let capabilities = OperatingProfile::Team.capabilities();
    assert!(capabilities.contains(&RuntimeCapability::ExecutionProfiles));
    assert!(capabilities.contains(&RuntimeCapability::ReplicaScaling));
    assert!(!capabilities.contains(&RuntimeCapability::DistributedServices));
    assert!(OperatingProfile::Team.authentication_required());
}

#[test]
fn distributed_adds_distributed_services() {
    assert!(OperatingProfile::Distributed.supports(RuntimeCapability::DistributedServices));
}

#[test]
fn paid_profiles_declare_their_minimum_license_tier() {
    use crate::licensing::LicenseTier;

    assert_eq!(OperatingProfile::Personal.required_license_tier(), None);
    assert_eq!(
        OperatingProfile::Team.required_license_tier(),
        Some(LicenseTier::Team)
    );
    assert_eq!(
        OperatingProfile::Distributed.required_license_tier(),
        Some(LicenseTier::Enterprise)
    );
}
