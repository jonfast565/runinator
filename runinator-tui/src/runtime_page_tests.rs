use super::*;

#[test]
fn navigation_wraps_and_only_offers_profiles_for_an_agent() {
    assert_eq!(RuntimePage::Overview.previous(false), RuntimePage::Logs);
    assert_eq!(RuntimePage::Logs.next(false), RuntimePage::Overview);
    assert_eq!(RuntimePage::Logs.next(true), RuntimePage::Profiles);
    assert_eq!(RuntimePage::Profiles.next(true), RuntimePage::Overview);
}
