use crate::{
    config::{SupervisorConfig, load_config, resolve_path},
    test_support::temp_dir,
};

#[test]
fn log_retention_defaults_bound_local_logs() {
    let config: SupervisorConfig = serde_json::from_str(
        r#"{
            "processes": [{"name": "worker", "command": "worker"}]
        }"#,
    )
    .unwrap();

    assert_eq!(config.log_retention.max_age_days, 7);
    assert_eq!(config.log_retention.max_files, 200);
    assert_eq!(config.log_retention.max_bytes, 512 * 1024 * 1024);
}

#[test]
fn partial_log_retention_config_keeps_other_defaults() {
    let config: SupervisorConfig = serde_json::from_str(
        r#"{
            "log_retention": {"max_files": 25},
            "processes": [{"name": "worker", "command": "worker"}]
        }"#,
    )
    .unwrap();

    assert_eq!(config.log_retention.max_files, 25);
    assert_eq!(config.log_retention.max_age_days, 7);
    assert_eq!(config.log_retention.max_bytes, 512 * 1024 * 1024);
}

#[test]
fn load_config_resolves_paths_relative_to_config_directory() {
    let dir = temp_dir("config").canonicalize().unwrap();
    let path = dir.join("supervisor.json");
    std::fs::write(
        &path,
        r#"{"state_dir":"state","processes":[{"name":"worker","command":"worker"}]}"#,
    )
    .unwrap();

    let (_, paths) = load_config(&path).unwrap();
    assert_eq!(paths.config_path, path);
    assert_eq!(paths.config_dir, dir);
    assert_eq!(paths.state_dir, dir.join("state"));
    assert_eq!(paths.control_dir, dir.join("state/control"));
    assert_eq!(resolve_path(&dir, &paths.state_dir), paths.state_dir);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn load_config_keeps_validation_error_kinds() {
    let dir = temp_dir("config-errors");
    let path = dir.join("supervisor.json");
    for (body, kind) in [
        ("not json", std::io::ErrorKind::InvalidData),
        (r#"{"processes":[]}"#, std::io::ErrorKind::InvalidInput),
    ] {
        std::fs::write(&path, body).unwrap();
        let error = load_config(&path).unwrap_err();
        assert_eq!(error.downcast_ref::<std::io::Error>().unwrap().kind(), kind);
    }
    std::fs::remove_file(&path).unwrap();
    let error = load_config(&path).unwrap_err();
    assert_eq!(
        error.downcast_ref::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    std::fs::remove_dir_all(dir).unwrap();
}
