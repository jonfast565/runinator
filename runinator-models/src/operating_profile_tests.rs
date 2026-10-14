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
fn only_distributed_requires_an_organization_context() {
    assert!(!OperatingProfile::Personal.organization_context_required());
    assert!(!OperatingProfile::Team.organization_context_required());
    assert!(OperatingProfile::Distributed.organization_context_required());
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

#[test]
fn public_profiles_resolve_to_explicit_runtime_dimensions() {
    assert_eq!(
        OperatingProfile::Personal.topology(),
        RuntimeTopology::Embedded
    );
    assert_eq!(
        OperatingProfile::Personal.access_mode(),
        AccessMode::LocalOwner
    );
    assert_eq!(
        OperatingProfile::Personal.network_exposure(),
        NetworkExposure::LocalOnly
    );
    assert_eq!(
        OperatingProfile::Team.topology(),
        RuntimeTopology::SingleNode
    );
    assert_eq!(
        OperatingProfile::Distributed.topology(),
        RuntimeTopology::Distributed
    );
}

#[test]
fn package_execution_policy_follows_profile_and_missing_policy_is_restrictive() {
    use crate::packages::{PackageExecutionMode, PackageExecutionPolicy};
    assert_eq!(
        OperatingProfile::Personal.package_execution_policy(),
        PackageExecutionPolicy::AllowHost
    );
    assert_eq!(
        OperatingProfile::Team.package_execution_policy(),
        PackageExecutionPolicy::AllowHost
    );
    let policy = OperatingProfile::Distributed.package_execution_policy();
    assert_eq!(
        policy.effective_mode(PackageExecutionMode::Host),
        PackageExecutionMode::Container
    );
    assert_eq!(PackageExecutionPolicy::default(), policy);
}
