use super::*;
use chrono::Utc;
use runinator_models::{json, packages::PackageDetail};

#[test]
fn observations_are_isolated_by_package_version_digest_tenant_and_activation() {
    let package_id = Uuid::new_v4();
    let version_id = Uuid::new_v4();
    let org_id = Uuid::new_v4();
    let now = Utc::now();
    let detail: PackageDetail = json!({
        "id": package_id, "org_id": org_id, "name": "test", "created_at": now, "updated_at": now,
        "versions": [{"id": version_id, "package_id": package_id, "version": 1, "artifact_digest": "sha256:abc", "manifest": {}, "runtime": {"runtime": "custom"}, "created_at": now}]
    }).decode().unwrap();
    let observation = json!({
        "binding": {"package_id": package_id, "package_name": "test", "version_id": version_id, "version": 1, "export_id": Uuid::new_v4(), "export_name": "run", "artifact_digest": "sha256:abc"},
        "cache_identity": "cache", "state": "ready", "started_at": now, "updated_at": now,
        "duration_millis": 10, "cache_hit": false, "error_code": null
    });
    let report = runinator_models::replicas::AgentStatusReport {
        package_executor: None,
        package_preparations: vec![observation.decode().unwrap()],
        ..Default::default()
    };
    let replica: ReplicaRecord = json!({
        "replica_id": Uuid::new_v4(), "replica_type": "worker", "instance_id": "worker", "runtime_id": "activation-1", "status": "live",
        "attributes": {"status": report}, "first_seen_at": now, "last_heartbeat_at": now, "last_seen_at": now, "registered_by_org_id": org_id
    }).decode().unwrap();
    let results = observations_for_package(vec![replica.clone()], &detail, Some(org_id));
    assert_eq!(results.len(), 1);
    assert!(!results[0].stale);
    assert_eq!(results[0].runtime_id, "activation-1");
    assert!(
        observations_for_package(vec![replica.clone()], &detail, Some(Uuid::new_v4())).is_empty()
    );
    let mut other = detail.clone();
    other.package.id = Uuid::new_v4();
    assert!(observations_for_package(vec![replica.clone()], &other, Some(org_id)).is_empty());
    other = detail.clone();
    other.versions[0].artifact_digest = "different".into();
    assert!(observations_for_package(vec![replica.clone()], &other, Some(org_id)).is_empty());
    let mut offline = replica;
    offline.status = ReplicaStatus::Offline;
    assert!(observations_for_package(vec![offline], &detail, Some(org_id))[0].stale);
}
