use super::*;

#[test]
fn personal_binds_only_to_loopback() {
    assert_eq!(
        bind_address(OperatingProfile::Personal, 8080),
        SocketAddr::from(([127, 0, 0, 1], 8080))
    );
}

#[test]
fn collaborative_profiles_bind_to_the_network_edge() {
    for profile in [OperatingProfile::Team, OperatingProfile::Distributed] {
        assert_eq!(
            bind_address(profile, 8080),
            SocketAddr::from(([0, 0, 0, 0], 8080))
        );
    }
}
