// integration tests against live MariaDB. the assertions are the shared parity body in
// `crate::dialect_parity` — ON DUPLICATE KEY upserts, UPDATE+SELECT claims, INSERT IGNORE, and
// reserved-word quoting are exactly what it covers. what this file owns is provisioning: each run
// creates a throwaway database and drops it afterwards, so the suite is independent.
//
// bring the engine up with runinator-database/tests/docker-compose.yml.

use super::*;
use crate::dialect_parity::{assert_dialect_parity, assert_skipped_firing_history};
use runinator_store::DatabaseImpl;
use sqlx::{AssertSqlSafe, Connection, MySqlConnection};
use uuid::Uuid;

fn base_url(variable: &str) -> Option<String> {
    std::env::var(variable)
        .ok()
        .filter(|url| !url.trim().is_empty())
}

// Split a `.../dbname` URL into the server URL and database name.
fn split_url(url: &str) -> (String, String) {
    let (server, db) = url
        .rsplit_once('/')
        .expect("url must contain a database path");
    (server.to_string(), db.to_string())
}

async fn fresh_unbootstrapped_db(variable: &str) -> Option<(MariaDb, String, String)> {
    let url = base_url(variable)?;
    let (server, _) = split_url(&url);
    let db = format!("runinator_test_{}", Uuid::new_v4().simple());
    let mut conn = MySqlConnection::connect(&server).await.unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}")))
        .execute(&mut conn)
        .await
        .unwrap();
    let db_url = format!("{server}/{db}");
    let pool = MariaDb::new(&db_url).await.unwrap();
    Some((pool, server, db))
}

async fn fresh_db(variable: &str) -> Option<(MariaDb, String, String)> {
    let (pool, server, db) = fresh_unbootstrapped_db(variable).await?;
    pool.run_init_scripts(&Vec::new()).await.unwrap();
    Some((pool, server, db))
}

async fn drop_db(pool: MariaDb, server: &str, db: &str) {
    pool.pool().close().await;
    let mut conn = MySqlConnection::connect(server).await.unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {db}")))
        .execute(&mut conn)
        .await
        .unwrap();
}
#[tokio::test]
async fn mariadb_full_lifecycle() {
    let Some((db, server, dbname)) = fresh_db("RUNINATOR_TEST_MARIADB_URL").await else {
        eprintln!("skipping: set RUNINATOR_TEST_MARIADB_URL to run MariaDB tests");
        return;
    };

    assert_dialect_parity(&db).await;

    drop_db(db, &server, &dbname).await;
}

#[tokio::test]
async fn mariadb_package_schema_upgrade() {
    let Some((db, server, dbname)) = fresh_unbootstrapped_db("RUNINATOR_TEST_MARIADB_URL").await
    else {
        return;
    };
    MARIADB_MIGRATOR
        .run_to(20260922000001, db.pool())
        .await
        .unwrap();
    crate::dialect_parity::package_schema_upgrade_tests::upgrade(&db).await;
    drop_db(db, &server, &dbname).await;
}

#[tokio::test]
async fn mariadb_skipped_firing_ranges() {
    let Some((db, server, dbname)) = fresh_db("RUNINATOR_TEST_MARIADB_URL").await else {
        return;
    };
    assert_skipped_firing_history(&db).await;
    drop_db(db, &server, &dbname).await;
}

#[tokio::test]
async fn mariadb_rejects_pre_047_database_without_mutation() {
    let Some((db, server, dbname)) = fresh_unbootstrapped_db("RUNINATOR_TEST_MARIADB_URL").await
    else {
        return;
    };
    sqlx::query("CREATE TABLE legacy_marker (id BIGINT PRIMARY KEY)")
        .execute(db.pool())
        .await
        .unwrap();

    let error = db.run_init_scripts(&[]).await.unwrap_err();
    assert!(error.to_string().contains("Pre-0.47 database unsupported"));
    let marker_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = 'legacy_marker'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    let ledger_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = '_sqlx_migrations'",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(marker_count, 1);
    assert_eq!(ledger_count, 0);
    drop_db(db, &server, &dbname).await;
}
