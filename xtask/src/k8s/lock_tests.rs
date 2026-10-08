use super::{LEASE_DURATION_SECS, lease_document, lease_is_available};
use chrono::{Duration, TimeZone, Utc};
use serde_json::json;

#[test]
fn held_lease_is_unavailable_until_its_duration_elapses() {
    let renewed = Utc.with_ymd_and_hms(2026, 9, 1, 12, 0, 0).unwrap();
    let lease = lease_document("holder", renewed);

    assert!(!lease_is_available(
        &lease,
        renewed + Duration::seconds(LEASE_DURATION_SECS - 1)
    ));
    assert!(lease_is_available(
        &lease,
        renewed + Duration::seconds(LEASE_DURATION_SECS)
    ));
}

#[test]
fn released_or_malformed_lease_is_available() {
    let now = Utc.with_ymd_and_hms(2026, 9, 1, 12, 0, 0).unwrap();
    assert!(lease_is_available(
        &json!({"spec": {"holderIdentity": "", "renewTime": "not-a-time"}}),
        now
    ));
    assert!(lease_is_available(
        &json!({"spec": {"holderIdentity": "stale", "renewTime": "not-a-time"}}),
        now
    ));
}

#[test]
fn lease_document_carries_owner_and_expiry_contract() {
    let now = Utc.with_ymd_and_hms(2026, 9, 1, 12, 0, 0).unwrap();
    let lease = lease_document("xtask/deploy/test", now);

    assert_eq!(
        lease
            .pointer("/spec/holderIdentity")
            .and_then(|v| v.as_str()),
        Some("xtask/deploy/test")
    );
    assert_eq!(
        lease
            .pointer("/spec/leaseDurationSeconds")
            .and_then(|v| v.as_i64()),
        Some(LEASE_DURATION_SECS)
    );
    assert_eq!(
        lease
            .pointer("/metadata/namespace")
            .and_then(|v| v.as_str()),
        Some("runinator-deploy-lock")
    );
}
