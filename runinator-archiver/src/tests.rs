use std::{
    fs::{self, File},
    io::Read,
};

use chrono::{TimeZone, Utc};
use flate2::read::GzDecoder;
use runinator_models::json;
#[cfg(feature = "sqlite")]
use runinator_models::server_settings::ArchiverSettings;
#[cfg(feature = "sqlite")]
use runinator_store::DatabaseImpl;
use runinator_store::archive::{ArchiveRow, ArchiveTable};
#[cfg(feature = "sqlite")]
use runinator_store::roles::{ArchiveStore, DeliveryStore};
use serde_json::Value;
use uuid::Uuid;

#[cfg(feature = "sqlite")]
use super::archive_one_batch;
use super::{ARCHIVE_FILE_EXTENSION, write_archive_jsonl_files};

#[test]
fn archive_writer_exports_gzipped_jsonl() {
    let root = std::env::temp_dir().join(format!("runinator-archive-test-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();

    let created_at = Utc.with_ymd_and_hms(2026, 6, 21, 12, 0, 0).unwrap();
    let rows = vec![
        ArchiveRow {
            mark_id: Uuid::new_v4(),
            table: ArchiveTable::WorkflowRuns,
            primary_key: Uuid::new_v4(),
            created_at,
            row: json!({ "id": "run-1", "status": "succeeded" }),
        },
        ArchiveRow {
            mark_id: Uuid::new_v4(),
            table: ArchiveTable::WorkflowRuns,
            primary_key: Uuid::new_v4(),
            created_at,
            row: json!({ "id": "run-2", "status": "failed" }),
        },
    ];

    write_archive_jsonl_files(&root, &rows).unwrap();

    let day_dir = root.join("2026-06-21");
    let files = fs::read_dir(&day_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(files.len(), 1);
    assert!(files[0].to_string_lossy().ends_with(ARCHIVE_FILE_EXTENSION));

    let mut content = String::new();
    GzDecoder::new(File::open(&files[0]).unwrap())
        .read_to_string(&mut content)
        .unwrap();

    assert!(content.starts_with('{'));
    assert!(!content.trim_start().starts_with('['));

    let lines = content.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 2);
    for line in lines {
        let value = serde_json::from_str::<Value>(line).unwrap();
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["source_table"], "workflow_runs");
        assert!(value["row"].is_object());
    }

    fs::remove_dir_all(&root).ok();
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn archive_pass_writes_cold_storage_before_deleting_source_rows() {
    let database_path =
        std::env::temp_dir().join(format!("runinator-archiver-pass-{}.db", Uuid::new_v4()));
    let archive_root =
        std::env::temp_dir().join(format!("runinator-archiver-pass-{}", Uuid::new_v4()));
    fs::create_dir_all(&archive_root).unwrap();
    let db = runinator_database::sqlite::SqliteDb::new(database_path.to_str().unwrap())
        .await
        .unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let dead_letter = db
        .record_dead_letter(json!({
            "channel": "ingress",
            "attempts": 3,
            "error": "old",
            "payload": {"kind": "test"},
        }))
        .await
        .unwrap();
    let id = Uuid::parse_str(
        dead_letter
            .get("id")
            .and_then(|value| value.as_str())
            .unwrap(),
    )
    .unwrap();
    let created_day = Utc::now().format("%F").to_string();
    db.mark_archive_candidates(
        ArchiveTable::DeadLetters,
        Utc::now() + chrono::Duration::days(1),
        10,
    )
    .await
    .unwrap();

    let policy = ArchiverSettings::default();
    let blocked_root = archive_root.join("blocked");
    fs::write(&blocked_root, b"not a directory").unwrap();
    assert!(
        archive_one_batch(&db, &blocked_root, &policy, "archiver-test")
            .await
            .is_err()
    );
    assert_eq!(db.fetch_dead_letters(None, 10).await.unwrap().len(), 1);
    archive_one_batch(&db, &archive_root, &policy, "archiver-test")
        .await
        .unwrap();

    assert!(db.fetch_dead_letters(None, 10).await.unwrap().is_empty());
    let day = archive_root.join(created_day);
    let file = fs::read_dir(day).unwrap().next().unwrap().unwrap().path();
    let mut content = String::new();
    GzDecoder::new(File::open(file).unwrap())
        .read_to_string(&mut content)
        .unwrap();
    let archived: Value = serde_json::from_str(content.lines().next().unwrap()).unwrap();
    assert_eq!(archived["source_table"], "dead_letters");
    assert_eq!(archived["row"]["id"], id.to_string());

    fs::remove_dir_all(&archive_root).ok();
    fs::remove_file(database_path).ok();
}

fn config_with_liveness(liveness_file: &str) -> crate::config::Config {
    use clap::Parser;
    let cli = crate::config::Cli::try_parse_from([
        "runinator-archiver",
        "--database",
        "sqlite",
        "--database-url",
        "sqlite::memory:",
        "--liveness-file",
        liveness_file,
    ])
    .unwrap();
    crate::config::Config::from_cli(cli).unwrap()
}

#[test]
fn registration_uses_the_default_broker_ingress() {
    let config = config_with_liveness("");
    assert_eq!(config.broker.broker_backend, "tcp");
    assert_eq!(config.broker.broker_ingress_topic, "runinator.ingress");
}

#[tokio::test]
async fn spawn_liveness_is_disabled_for_a_blank_path() {
    let config = config_with_liveness("");
    let shutdown = std::sync::Arc::new(tokio::sync::Notify::new());
    assert!(super::spawn_liveness(&config, shutdown).is_none());
}

#[tokio::test]
async fn spawn_liveness_writes_the_configured_file() {
    let mut path = std::env::temp_dir();
    path.push(format!("runinator-archiver-liveness-{}", Uuid::new_v4()));
    let config = config_with_liveness(&path.to_string_lossy());

    let shutdown = std::sync::Arc::new(tokio::sync::Notify::new());
    let handle =
        super::spawn_liveness(&config, shutdown.clone()).expect("a path should spawn a task");

    for _ in 0..50 {
        if path.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(path.exists(), "archiver should touch its liveness file");

    shutdown.notify_waiters();
    tokio::time::timeout(std::time::Duration::from_secs(5), handle)
        .await
        .expect("liveness task should stop after shutdown")
        .expect("liveness task should not panic");
    let _ = std::fs::remove_file(&path);
}
