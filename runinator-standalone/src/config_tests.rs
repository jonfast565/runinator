use super::*;

#[test]
fn cli_resolves_runtime_counts_and_disables_optional_components() {
    let cli = Cli::try_parse_from([
        "runinator-standalone",
        "--workers",
        "3",
        "--engines",
        "2",
        "--wakers",
        "0",
        "--no-desktop-agent",
        "--no-default-pack",
        "start",
        "--foreground",
    ])
    .unwrap();

    let config = cli.resolved_config().unwrap();
    assert!(cli.command.runs_foreground());
    assert!(!cli.command.tui_requested());
    assert_eq!(config.workers, 3);
    assert_eq!(config.engines, 2);
    assert_eq!(config.wakers, 0);
    assert!(!config.desktop_agent);
    assert!(config.packs.is_empty());
}

#[test]
fn tui_keeps_start_and_restart_in_the_foreground() {
    for command in ["start", "restart"] {
        let cli = Cli::try_parse_from(["runinator-standalone", command, "--tui"]).unwrap();
        assert!(cli.command.runs_foreground());
        assert!(cli.command.tui_requested());
    }
}

#[test]
fn ordinary_start_remains_daemonized() {
    let cli = Cli::try_parse_from(["runinator-standalone", "start"]).unwrap();
    assert!(!cli.command.runs_foreground());
    assert!(!cli.command.tui_requested());
}

#[test]
fn status_accepts_json_with_or_without_watch() {
    for args in [
        vec!["runinator-standalone", "status", "--json"],
        vec!["runinator-standalone", "status", "--watch", "--json"],
    ] {
        let cli = Cli::try_parse_from(args).unwrap();
        assert!(matches!(cli.command, Command::Status { json: true, .. }));
    }
}

#[test]
fn personal_is_the_default_auth_free_profile() {
    let cli = Cli::try_parse_from(["runinator-standalone", "--no-default-pack", "serve"]).unwrap();
    let config = cli.resolved_config().unwrap();
    assert_eq!(
        config.profile,
        runinator_models::operating_profile::OperatingProfile::Personal
    );
    assert!(!config.auth_enabled);
}

#[test]
fn team_enables_auth_and_accepts_sqlite() {
    let cli = Cli::try_parse_from([
        "runinator-standalone",
        "--profile",
        "team",
        "--no-default-pack",
        "serve",
    ])
    .unwrap();
    let config = cli.resolved_config().unwrap();
    assert_eq!(
        config.profile,
        runinator_models::operating_profile::OperatingProfile::Team
    );
    assert!(config.auth_enabled);
}

#[test]
fn personal_and_team_defaults_keep_filesystem_data_under_runinator_home() {
    let data_root = runinator_platform::app_data::app_data_dir().unwrap();

    for profile in ["personal", "team"] {
        let cli = Cli::try_parse_from([
            "runinator-standalone",
            "--profile",
            profile,
            "--no-default-pack",
            "serve",
        ])
        .unwrap();
        let config = cli.resolved_config().unwrap();

        assert!(config.state_dir.starts_with(&data_root));
        assert!(config.sqlite_path.starts_with(&data_root));
        assert!(config.state_dir.join("blobs").starts_with(&data_root));
    }
}

#[test]
fn standalone_refuses_distributed_profile() {
    let distributed = Cli::try_parse_from([
        "runinator-standalone",
        "--profile",
        "distributed",
        "--no-default-pack",
        "serve",
    ])
    .unwrap();
    assert!(
        distributed
            .resolved_config()
            .unwrap_err()
            .to_string()
            .contains("personal and team")
    );
}

#[test]
fn relative_pack_and_ctl_paths_are_resolved_before_daemonization() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let cli = Cli::try_parse_from([
        "runinator-standalone",
        "--pack",
        workspace.join("packs/hello-world").to_str().unwrap(),
        "--ctl-path",
        workspace
            .join("target/debug/runinatorctl")
            .to_str()
            .unwrap(),
        "start",
    ])
    .unwrap();

    let config = cli.resolved_config().unwrap();
    assert!(config.state_dir.is_absolute());
    assert!(config.sqlite_path.is_absolute());
    assert!(config.packs[0].is_absolute());
    assert!(config.ctl_path.as_ref().unwrap().is_absolute());
}

#[test]
fn config_file_paths_are_relative_to_the_config_and_keep_spaces() {
    let root = std::env::temp_dir().join(format!(
        "runinator standalone paths {}",
        uuid::Uuid::now_v7()
    ));
    let pack = root.join("pack with spaces");
    std::fs::create_dir_all(&pack).unwrap();
    let config = StandaloneConfig {
        state_dir: "state with spaces".into(),
        profile: runinator_models::operating_profile::OperatingProfile::Personal,
        database: "sqlite".into(),
        sqlite_path: "data/runinator db.sqlite".into(),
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
        auth_enabled: false,
        desktop_agent: false,
        packs: vec!["pack with spaces".into()],
        ctl_path: Some("bin/runinator ctl".into()),
    };
    let path = root.join("standalone config.json");
    std::fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
    let cli = Cli::try_parse_from([
        "runinator-standalone",
        "--config-json",
        path.to_str().unwrap(),
        "serve",
    ])
    .unwrap();
    let resolved = cli.resolved_config().unwrap();
    assert_eq!(resolved.packs, vec![pack]);
    assert_eq!(resolved.state_dir, root.join("state with spaces"));
    assert_eq!(resolved.sqlite_path, root.join("data/runinator db.sqlite"));
    assert_eq!(resolved.ctl_path, Some(root.join("bin/runinator ctl")));
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(not(windows))]
#[test]
fn windows_paths_explain_the_wsl_mapping() {
    let cli = Cli::try_parse_from([
        "runinator-standalone",
        "--pack",
        r"C:\\repo\\packs\\hello-world",
        "start",
    ])
    .unwrap();

    let error = cli.resolved_config().unwrap_err().to_string();
    assert!(error.contains("/mnt/<drive>/"));
}

#[test]
fn worker_labels_parse_into_routing_pairs() {
    // a workspace phase that requires `capability=git` is pinned to a worker carrying it, and the
    // single local worker advertises nothing by default, so the phase has no worker to run on.
    assert_eq!(
        parse_worker_labels(Some("capability=git,runner=desktop")),
        BTreeMap::from([
            ("capability".to_string(), "git".to_string()),
            ("runner".to_string(), "desktop".to_string()),
        ])
    );
    // a stray comma or a bare word should not stop the stack from starting
    assert_eq!(
        parse_worker_labels(Some("capability=git,,bare,=novalue,nokey=")),
        BTreeMap::from([("capability".to_string(), "git".to_string())])
    );
    assert!(parse_worker_labels(None).is_empty());
}
