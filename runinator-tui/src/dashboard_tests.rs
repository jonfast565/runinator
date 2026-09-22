use super::*;
use runinator_models::operating_profile::OperatingProfile;

#[test]
fn dashboard_title_tracks_profile_changes() {
    let dashboard = Dashboard::default();
    assert_eq!(dashboard.snapshot().title, "Runinator (Unknown) - Runtime");
    dashboard.identify(Some(OperatingProfile::Team), "Standalone");
    assert_eq!(dashboard.snapshot().title, "Runinator (Team) - Standalone");
    dashboard.identify(Some(OperatingProfile::Personal), "Standalone");
    assert_eq!(
        dashboard.snapshot().title,
        "Runinator (Personal) - Standalone"
    );
}
