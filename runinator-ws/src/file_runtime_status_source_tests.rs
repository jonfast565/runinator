use super::file_runtime_status_source::FileRuntimeStatusSource;
use runinator_ws_runtime::local_runtime_status_source::LocalRuntimeStatusSource;

#[tokio::test]
async fn absent_and_corrupt_hosts_preserve_status_semantics() {
    let directory = std::env::temp_dir().join(format!("runinator-status-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&directory).unwrap();
    let supervisor = directory.join("supervisor.json");
    let standalone = directory.join("standalone.json");
    let source = FileRuntimeStatusSource::with_paths(supervisor.clone(), standalone.clone());
    assert_eq!(
        source.supervisor_status().await.unwrap()["configured"],
        false
    );
    assert_eq!(
        source.local_runtime_status().await.unwrap()["configured"],
        false
    );
    std::fs::write(&supervisor, "broken").unwrap();
    assert!(source.supervisor_status().await.is_err());
    assert_eq!(
        source.local_runtime_status().await.unwrap()["configured"],
        false
    );
    std::fs::write(&supervisor, serde_json::to_vec(&serde_json::json!({
        "supervisor_pid": 42, "config_path":"test", "started_at":"2026-10-08T00:00:00Z", "updated_at":"2026-10-08T00:00:01Z", "processes": []
    })).unwrap()).unwrap();
    assert_eq!(
        source.local_runtime_status().await.unwrap()["host_kind"],
        "supervisor"
    );
    std::fs::write(&standalone, serde_json::to_vec(&serde_json::json!({
        "version":1, "host_id":"test", "host_kind":"standalone", "pid":43, "started_at":"2026-10-08T00:00:00Z", "updated_at":"2026-10-08T00:00:01Z", "components":[], "log_location":"test"
    })).unwrap()).unwrap();
    assert_eq!(source.local_runtime_status().await.unwrap()["pid"], 43);
    std::fs::remove_dir_all(directory).unwrap();
}
