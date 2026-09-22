use super::*;

#[test]
fn every_local_durable_default_is_beneath_the_runinator_home() {
    let root = app_data_dir().unwrap();
    let paths = [
        default_log_path().unwrap(),
        default_sqlite_path().unwrap(),
        default_supervisor_state_dir().unwrap(),
        default_supervisor_config_path().unwrap(),
        default_secret_bundle_path().unwrap(),
        app_data_path("blobs").unwrap(),
        app_data_path("standalone").unwrap(),
        app_data_path("workspaces").unwrap(),
        app_data_path("worker").unwrap(),
        app_data_path("agent").unwrap(),
        app_data_path("plugins").unwrap(),
    ];

    assert!(paths.iter().all(|path| path.starts_with(&root)));
}
