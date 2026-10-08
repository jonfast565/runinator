use std::{fs, path::PathBuf, str::FromStr};

use log::{debug, info};
use runinator_platform::errors::SendableError;
use sqlx::{
    AssertSqlSafe, ConnectOptions, MySqlPool,
    migrate::Migrator,
    mysql::{MySqlConnectOptions, MySqlPoolOptions},
};

use crate::{
    backend::{SqlBackend, SqlStore},
    pool::{pool_acquire_timeout, pool_max_connections},
    queries::SqlDialect,
};

static MARIADB_MIGRATOR: Migrator = sqlx::migrate!("./migrations/mariadb");

pub struct MariaDbBackend {
    pub pool: MySqlPool,
}

#[cfg(test)]
#[path = "mariadb_tests.rs"]
mod tests;

impl MariaDbBackend {
    pub async fn new(connection_str: &str) -> Result<Self, SendableError> {
        let options = MySqlConnectOptions::from_str(connection_str)?
            .log_statements(log::LevelFilter::Debug)
            .log_slow_statements(log::LevelFilter::Warn, std::time::Duration::from_secs(1));

        // bound the pool and time out acquisition so a request flood cannot open unbounded
        // connections and a saturated pool fails fast; both env-tunable (see the `pool` module).
        let pool = MySqlPoolOptions::new()
            .max_connections(pool_max_connections())
            .acquire_timeout(pool_acquire_timeout())
            .connect_with(options)
            .await?;
        Ok(Self { pool })
    }

    pub async fn bootstrap(&self) -> Result<(), SendableError> {
        info!("Running embedded MariaDB bootstrap");
        self.ensure_supported_schema().await?;
        MARIADB_MIGRATOR
            .run(&self.pool)
            .await
            .map_err(|err| -> SendableError { Box::new(err) })?;
        Ok(())
    }

    async fn ensure_supported_schema(&self) -> Result<(), SendableError> {
        let table_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_type = 'BASE TABLE'",
        )
        .fetch_one(&self.pool)
        .await?;
        if table_count == 0 {
            return Ok(());
        }
        let ledger_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = '_sqlx_migrations'",
        )
        .fetch_one(&self.pool)
        .await?;
        if ledger_count != 1 {
            return Err(crate::errors::PRE_047_DATABASE_UNSUPPORTED
                .error("existing MariaDB database has no 0.47 baseline ledger"));
        }
        let migration_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
            .fetch_one(&self.pool)
            .await?;
        let baseline_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM _sqlx_migrations WHERE version = ? AND success = true",
        )
        .bind(crate::V047_BASELINE_VERSION)
        .fetch_one(&self.pool)
        .await?;
        if migration_count >= 1 && baseline_count == 1 {
            return Ok(());
        }
        Err(crate::errors::PRE_047_DATABASE_UNSUPPORTED
            .error("existing MariaDB database was not created from the 0.47 baseline"))
    }

    async fn execute_script(&self, script: &str) -> Result<(), SendableError> {
        let sql = script.trim();
        if sql.is_empty() {
            return Ok(());
        }

        for statement in sql.split(';') {
            let stmt = statement.trim();
            if stmt.is_empty() {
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

impl SqlBackend for MariaDbBackend {
    type Db = sqlx::MySql;

    fn pool(&self) -> &MySqlPool {
        &self.pool
    }

    fn from_pool(pool: MySqlPool) -> Self {
        Self { pool }
    }

    fn dialect(&self) -> SqlDialect {
        SqlDialect::MariaDb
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

/// the MariaDB-backed store.
///
/// `SqlStore` is what carries the `DatabaseImpl` implementation; this alias keeps `MariaDb` the name
/// callers use, so the wrapper is invisible outside this crate.
pub type MariaDb = SqlStore<MariaDbBackend>;

impl SqlStore<MariaDbBackend> {
    pub async fn new(connection_str: &str) -> Result<Self, SendableError> {
        Ok(SqlStore::from_backend(
            MariaDbBackend::new(connection_str).await?,
        ))
    }
}
