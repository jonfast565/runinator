use super::*;

#[tokio::test]
async fn package_schema_upgrade_preserves_ids_grants_artifacts_and_pins() {
    let path =
        std::env::temp_dir().join(format!("runinator-package-upgrade-{}.db", Uuid::now_v7()));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    SQLITE_MIGRATOR
        .run_to(20260922000001, db.pool())
        .await
        .unwrap();
    crate::dialect_parity::package_schema_upgrade_tests::upgrade(&db).await;
    db.pool().close().await;
    let _ = std::fs::remove_file(path);
}
