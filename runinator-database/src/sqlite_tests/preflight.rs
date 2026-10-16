//! hard 0.47 database boundary checks.

use super::*;

#[tokio::test]
async fn nonempty_pre_047_database_is_rejected_without_mutation() {
    let path = std::env::temp_dir().join(format!("runinator-pre-047-{}.db", Uuid::now_v7()));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    sqlx::query("CREATE TABLE legacy_marker (id INTEGER PRIMARY KEY)")
        .execute(db.pool())
        .await
        .unwrap();

    let error = db.run_init_scripts(&[]).await.unwrap_err();
    assert!(error.to_string().contains("Pre-0.47 database unsupported"));
    let marker_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'legacy_marker'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    let ledger_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(marker_count, 1);
    assert_eq!(ledger_count, 0);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn v047_baseline_is_idempotently_accepted() {
    let path = std::env::temp_dir().join(format!("runinator-v047-{}.db", Uuid::now_v7()));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&[]).await.unwrap();
    db.run_init_scripts(&[]).await.unwrap();

    let versions: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations")
        .fetch_all(db.pool())
        .await
        .unwrap();
    assert_eq!(
        versions,
        vec![
            crate::V047_BASELINE_VERSION,
            20260922000001,
            20261013000001,
            20261014000001,
            20261016000001
        ]
    );

    let _ = std::fs::remove_file(path);
}
