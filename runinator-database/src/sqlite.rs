use std::{fs, path::PathBuf};

use log::{debug, info};
use runinator_platform::errors::SendableError;
use sqlx::{
    AssertSqlSafe, ConnectOptions, SqlitePool,
    migrate::Migrator,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::{
    backend::{SqlBackend, SqlStore},
    pool::pool_acquire_timeout,
    queries::SqlDialect,
};

static SQLITE_MIGRATOR: Migrator = sqlx::migrate!("./migrations/sqlite");

pub struct SqliteBackend {
    pub pool: SqlitePool,
}

#[cfg(test)]
#[path = "sqlite_tests/mod.rs"]
mod tests;

impl SqliteBackend {
    pub async fn new(filename: &str) -> Result<Self, SendableError> {
        // wal, not the default rollback journal: the embedded topology points a web service, an
        // engine loop, a waker and a worker at one file, and under `delete` a writer blocks every
        // reader, which surfaces as `database is locked` on longer writes such as a pack import.
        // `normal` synchronous is the durability level wal is designed around.
        let options = SqliteConnectOptions::new()
            .filename(filename)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(std::time::Duration::from_secs(5));
        let options_with_logs = options
            .log_statements(log::LevelFilter::Debug)
            .log_slow_statements(log::LevelFilter::Warn, std::time::Duration::from_secs(1));
        let unmutable_options = options_with_logs.clone();
        // bound acquisition so a saturated pool fails fast instead of parking the caller. the
        // connection count is left at the driver default: sqlite serializes writes, so raising it
        // trades few gains for more lock contention on the single file.
        let connection = SqlitePoolOptions::new()
            .acquire_timeout(pool_acquire_timeout())
            .connect_with(unmutable_options)
            .await?;
        Ok(SqliteBackend { pool: connection })
    }

    pub async fn bootstrap(&self) -> Result<(), SendableError> {
        info!("Running embedded SQLite bootstrap");
        self.ensure_supported_schema().await?;
        SQLITE_MIGRATOR
            .run(&self.pool)
            .await
            .map_err(|err| -> SendableError { Box::new(err) })?;
        Ok(())
    }

    async fn ensure_supported_schema(&self) -> Result<(), SendableError> {
        let table_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        )
        .fetch_one(&self.pool)
        .await?;
        if table_count == 0 {
            return Ok(());
        }
        let ledger_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
        )
        .fetch_one(&self.pool)
        .await?;
        if ledger_count != 1 {
            return Err(crate::errors::PRE_047_DATABASE_UNSUPPORTED
                .error("existing SQLite database has no 0.47 baseline ledger"));
        }
        let migration_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
            .fetch_one(&self.pool)
            .await?;
        let baseline_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM _sqlx_migrations WHERE version = ? AND success = 1",
        )
        .bind(crate::V047_BASELINE_VERSION)
        .fetch_one(&self.pool)
        .await?;
        if migration_count >= 1 && baseline_count == 1 {
            return Ok(());
        }
        Err(crate::errors::PRE_047_DATABASE_UNSUPPORTED
            .error("existing SQLite database was not created from the 0.47 baseline"))
    }

    async fn execute_script(&self, script: &str) -> Result<(), SendableError> {
        let sql = script.trim();
        if sql.is_empty() {
            debug!("No SQL to execute");
            return Ok(());
        }

        for statement in sql.split(';') {
            let stmt = statement.trim();
            if stmt.is_empty() {
                debug!("Skipping empty statement");
                continue;
            }

            let query_result = sqlx::query(AssertSqlSafe(stmt)).execute(&self.pool).await?;
            debug!(
                "Init scripts: {} row(s) affected",
                query_result.rows_affected()
            );
        }

        Ok(())
    }
}

impl SqlBackend for SqliteBackend {
    type Db = sqlx::Sqlite;

    fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    fn from_pool(pool: SqlitePool) -> Self {
        Self { pool }
    }

    fn dialect(&self) -> SqlDialect {
        SqlDialect::Sqlite
    }

    async fn init(&self, paths: &[String]) -> Result<(), SendableError> {
        self.bootstrap().await?;
        for path in paths.iter() {
            let path_info = PathBuf::from(path);
            if path_info.extension().and_then(|ext| ext.to_str()) == Some("sql") {
                info!("Running {}", path_info.display());
                let script = fs::read_to_string(path_info.as_path())?;
                self.execute_script(&script).await?;
            }
        }
        Ok(())
    }
}

/// the sqlite-backed store.
///
/// `SqlStore` is what carries the `DatabaseImpl` implementation; this alias keeps `SqliteDb` the name
/// callers use, so the wrapper is invisible outside this crate.
pub type SqliteDb = SqlStore<SqliteBackend>;

impl SqlStore<SqliteBackend> {
    pub async fn new(filename: &str) -> Result<Self, SendableError> {
        Ok(SqlStore::from_backend(SqliteBackend::new(filename).await?))
    }
}
