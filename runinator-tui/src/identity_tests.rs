use super::*;

#[test]
fn titles_name_the_actual_edition_or_unknown() {
    assert_eq!(
        title(Some(OperatingProfile::Personal), "Standalone"),
        "Runinator (Personal) - Standalone"
    );
    assert_eq!(
        title(Some(OperatingProfile::Team), "Desktop Agent"),
        "Runinator (Team) - Desktop Agent"
    );
    assert_eq!(
        title(Some(OperatingProfile::Distributed), "Web Service"),
        "Runinator (Distributed) - Web Service"
    );
    assert_eq!(title(None, "Waker"), "Runinator (Unknown) - Waker");
}
