use std::collections::BTreeMap;

use crate::{
    config::ProcessConfig,
    control::{ControlCommand, drain, enqueue},
    test_support::temp_dir,
};

#[test]
fn enqueue_then_drain_round_trips_in_order() {
    let dir = temp_dir("order");

    let mut env = BTreeMap::new();
    env.insert("KEY".to_string(), "VALUE".to_string());
    let process = ProcessConfig {
        name: "worker-1".to_string(),
        command: "./worker".to_string(),
        args: vec!["--flag".to_string()],
        cwd: None,
        env,
        autostart: true,
        restart_on_failure: true,
        max_restarts_per_minute: 10,
        command_windows: None,
        args_windows: None,
    };

    enqueue(&dir, &ControlCommand::Add { process }).unwrap();
    enqueue(
        &dir,
        &ControlCommand::Start {
            name: "worker-1".to_string(),
        },
    )
    .unwrap();
    enqueue(
        &dir,
        &ControlCommand::Remove {
            name: "worker-1".to_string(),
        },
    )
    .unwrap();

    let drained = drain(&dir);
    assert_eq!(drained.len(), 3);
    assert!(matches!(drained[0], ControlCommand::Add { .. }));
    assert!(matches!(drained[1], ControlCommand::Start { .. }));
    assert!(matches!(drained[2], ControlCommand::Remove { .. }));

    // draining a second time yields nothing because the queue was consumed.
    assert!(drain(&dir).is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn drain_skips_malformed_files() {
    let dir = temp_dir("malformed");
    std::fs::write(dir.join("00000.json"), b"not json").unwrap();
    enqueue(
        &dir,
        &ControlCommand::Stop {
            name: "worker-2".to_string(),
        },
    )
    .unwrap();

    let drained = drain(&dir);
    assert_eq!(drained.len(), 1);
    assert!(matches!(drained[0], ControlCommand::Stop { .. }));
    assert!(!dir.join("00000.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn drain_preserves_temporary_and_unrelated_files() {
    let dir = temp_dir("ignored");
    let temporary = dir.join(".pending.json.tmp");
    let unrelated = dir.join("notes.txt");
    std::fs::write(&temporary, b"pending").unwrap();
    std::fs::write(&unrelated, b"notes").unwrap();
    // a json-named directory is unreadable as a command and cannot be removed as a file.
    let unreadable = dir.join("00000.json");
    std::fs::create_dir(&unreadable).unwrap();
    enqueue(
        &dir,
        &ControlCommand::Start {
            name: "worker".into(),
        },
    )
    .unwrap();

    let commands = drain(&dir);
    assert_eq!(commands.len(), 1);
    assert!(matches!(&commands[0], ControlCommand::Start { name } if name == "worker"));
    assert!(temporary.exists());
    assert!(unrelated.exists());
    assert!(unreadable.is_dir());
    assert!(drain(&dir).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn drain_missing_directory_is_empty() {
    let dir = temp_dir("missing");
    std::fs::remove_dir(&dir).unwrap();
    assert!(drain(&dir).is_empty());
}
