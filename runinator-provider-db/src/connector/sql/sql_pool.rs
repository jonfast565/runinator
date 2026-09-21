use super::*;

/// a live pool for one of the sql backends. connections are opened per provider call and closed
/// on the way out; a workflow task is not a hot path, and this keeps the desktop agent from
/// holding sockets open between runs.
pub(super) enum SqlPool {
    #[cfg(feature = "postgres")]
    Postgres(PgPool),
    #[cfg(feature = "mariadb")]
    MariaDb(MySqlPool),
    #[cfg(feature = "sqlite")]
    Sqlite(SqlitePool),
}

impl SqlPool {
    pub(super) async fn close(&self) {
        match self {
            #[cfg(feature = "postgres")]
            SqlPool::Postgres(pool) => pool.close().await,
            #[cfg(feature = "mariadb")]
            SqlPool::MariaDb(pool) => pool.close().await,
            #[cfg(feature = "sqlite")]
            SqlPool::Sqlite(pool) => pool.close().await,
        }
    }
}
