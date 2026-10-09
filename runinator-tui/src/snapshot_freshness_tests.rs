//! Freshness must not be inferred from successful JSON decoding.
use super::*;

#[test]
fn live_snapshot_is_fresh_and_dead_host_is_not() {
    let now = chrono::Utc::now().to_rfc3339();
    assert!(warning(std::process::id(), &now).is_none());
    assert!(warning(0, &now).unwrap().contains("not running"));
}

#[test]
fn old_invalid_and_future_timestamps_are_stale() {
    let pid = std::process::id();
    let old = (chrono::Utc::now() - chrono::Duration::seconds(30)).to_rfc3339();
    let future = (chrono::Utc::now() + chrono::Duration::seconds(30)).to_rfc3339();
    assert!(warning(pid, &old).unwrap().contains("stale"));
    assert!(warning(pid, "invalid").unwrap().contains("invalid"));
    assert!(warning(pid, &future).unwrap().contains("future"));
}
