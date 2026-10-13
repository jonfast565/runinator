use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_sqlite_path() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let suffix = runinator_platform::time::unix_timestamp_nanos();
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir()
        .join(format!("runinator-service-bootstrap-{suffix}-{sequence}"))
        .join("runinator.db")
}

#[tokio::test]
async fn resolves_sqlite_database_and_creates_its_parent() {
    let path = unique_sqlite_path();
    let database = DatabaseResource::resolve(DatabaseRequest {
        backend: DatabaseBackend::Sqlite,
        sqlite_path: Some(path.clone()),
        database_url: None,
    })
    .await
    .unwrap();
    assert_eq!(database.backend().label(), "sqlite");
    assert_eq!(database.sqlite_connection(), path.to_string_lossy());
    assert!(path.parent().unwrap().exists());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn prepares_sqlite_parent_before_rejecting_missing_remote_url() {
    for backend in [DatabaseBackend::Postgres, DatabaseBackend::Mariadb] {
        let path = unique_sqlite_path();
        let result = DatabaseResource::resolve(DatabaseRequest {
            backend,
            sqlite_path: Some(path.clone()),
            database_url: None,
        })
        .await;
        let parent_exists = path.parent().unwrap().exists();
        if parent_exists {
            std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
        let error = result.unwrap_err();
        assert!(matches!(error, ServerBootstrapError::Database(_)));
        assert_eq!(
            error.to_string(),
            "database startup: --database-url must be provided when --database=postgres/mariadb"
        );
        assert!(parent_exists);
    }
}
