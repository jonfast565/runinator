use super::*;
use runinator_models::packages::PackageBinding;
use uuid::Uuid;

#[test]
fn heartbeat_snapshot_bound_retains_most_recent_observations() {
    let now = Utc::now();
    let mut records = Observations::new();
    for index in 0..150 {
        let record = PackagePreparationObservation {
            binding: PackageBinding {
                implementation: Default::default(),
                package_id: Uuid::new_v4(),
                package_name: "package".into(),
                namespace: None,
                version_id: Uuid::new_v4(),
                version: 1,
                export_id: Uuid::new_v4(),
                export_name: "run".into(),
                artifact_digest: "digest".into(),
                authoring_provider: None,
            },
            cache_identity: index.to_string(),
            state: PackagePreparationState::Ready,
            started_at: now,
            updated_at: now + chrono::Duration::milliseconds(index),
            duration_millis: 1,
            cache_hit: false,
            error_code: None,
            error_summary: None,
        };
        insert_record(&mut records, index.to_string(), record, PathBuf::new());
    }
    assert_eq!(records.len(), 128);
    assert!(!records.contains_key("21"));
    assert!(records.contains_key("22"));
    assert!(records.contains_key("149"));
}
