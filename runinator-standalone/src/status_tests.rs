use super::*;

use runinator_models::{local_runtime::LocalRuntimeHostKind, operating_profile::OperatingProfile};
use std::collections::BTreeMap;

fn config() -> StandaloneConfig {
    StandaloneConfig {
        state_dir: std::env::temp_dir().join("runinator-status-test"),
        profile: OperatingProfile::Team,
        database: "sqlite".into(),
        sqlite_path: std::env::temp_dir().join("runinator-status-test.sqlite"),
        database_url: None,
        workers: 1,
        worker_labels: BTreeMap::new(),
        engines: 1,
        wakers: 1,
        worker_concurrency: 1,
        engine_concurrency: 1,
        api_port: 8080,
        broker_port: 7070,
        blob_port: 9100,
        adapter_port: 8790,
        auth_enabled: true,
        desktop_agent: false,
        packs: Vec::new(),
        ctl_path: None,
    }
}

fn snapshot() -> LocalDashboardSnapshot {
    LocalDashboardSnapshot {
        version: 2,
        host_id: "test-host".into(),
        host_kind: LocalRuntimeHostKind::Standalone,
        active_profile: Some(OperatingProfile::Personal),
        pid: std::process::id(),
        started_at: (Utc::now() - chrono::TimeDelta::seconds(60)).to_rfc3339(),
        updated_at: Utc::now().to_rfc3339(),
        resource_samples: Vec::new(),
        components: vec![LocalRuntimeComponentSnapshot {
            id: "worker-1".into(),
            kind: "worker".into(),
            status: "running".into(),
            restarts: 2,
            uptime_seconds: Some(30),
            last_error: None,
        }],
        log_location: "/tmp/standalone.log".into(),
    }
}

#[test]
fn status_uses_active_profile_instead_of_requested_configuration() {
    let report = StatusReport::from_snapshot(&config(), Some(snapshot()));
    assert_eq!(report.edition, "Personal");
    assert_eq!(report.state, "running");
    assert_eq!(report.restarts, 2);
    assert_eq!(report.running, 1);
    let json: serde_json::Value = serde_json::to_value(report).unwrap();
    assert_eq!(json["edition"], "Personal");
    assert_eq!(json["api_url"], "http://127.0.0.1:8080");
}

#[test]
fn old_snapshots_deserialize_with_unknown_edition() {
    let mut old = serde_json::to_value(snapshot()).unwrap();
    old.as_object_mut().unwrap().remove("active_profile");
    old["version"] = 1.into();
    let snapshot: LocalDashboardSnapshot = serde_json::from_value(old).unwrap();
    let report = StatusReport::from_snapshot(&config(), Some(snapshot));
    assert_eq!(report.edition, "Unknown");
}

#[test]
fn old_snapshot_age_is_reported_as_stale() {
    let mut snapshot = snapshot();
    snapshot.updated_at = (Utc::now() - chrono::TimeDelta::seconds(20)).to_rfc3339();
    let report = StatusReport::from_snapshot(&config(), Some(snapshot));
    assert_eq!(report.state, "stale");
    assert!(report.snapshot_age_seconds.unwrap() >= 19);
}

#[test]
fn dead_snapshot_pid_is_reported_as_stopped() {
    let mut snapshot = snapshot();
    snapshot.pid = u32::MAX;
    let report = StatusReport::from_snapshot(&config(), Some(snapshot));
    assert_eq!(report.state, "stopped");
}
