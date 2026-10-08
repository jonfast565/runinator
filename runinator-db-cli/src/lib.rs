//! shared CLI-side helpers for selecting and constructing a runinator database backend.

use std::path::{Path, PathBuf};

#[cfg(feature = "mariadb")]
pub use runinator_database::mariadb::MariaDb;
#[cfg(feature = "postgres")]
pub use runinator_database::postgres::PostgresDb;
#[cfg(feature = "sqlite")]
pub use runinator_database::sqlite::SqliteDb;

mod database_backend;
pub use database_backend::DatabaseBackend;

/// Resolve the non-SQLite URL, returning the same user-facing error for every executable.
pub fn required_database_url(
    database_url: Option<String>,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    database_url
        .ok_or_else(|| "--database-url must be provided when --database=postgres/mariadb".into())
}

/// Ensure the parent directory of a SQLite path exists and return the connection string.
pub async fn prepare_sqlite_path(path: PathBuf) -> Result<String, std::io::Error> {
    prepare_sqlite_parent(&path).await?;
    Ok(path.to_string_lossy().into_owned())
}

async fn prepare_sqlite_parent(path: &Path) -> Result<(), std::io::Error> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    tokio::fs::create_dir_all(parent).await
}

/// construct the concrete database for `$backend`, bind it to `$db`, and run `$body`.
///
/// `sqlite` and `url` are connection-string expressions evaluated only in their matching
/// arm, so each arm can resolve (and error on) just the inputs it needs. `$body` is
/// expanded once per backend with `$db` bound to an `Arc<concrete db>`; it may use `.await`
/// and `?` from the surrounding async context.
#[macro_export]
macro_rules! dispatch_database {
    ($backend:expr, sqlite: $sqlite:expr, url: $url:expr, |$db:ident| $body:block) => {
        match $backend {
            #[cfg(feature = "sqlite")]
            $crate::DatabaseBackend::Sqlite => {
                let __conn: String = $sqlite;
                let $db = ::std::sync::Arc::new($crate::SqliteDb::new(&__conn).await?);
                $body
            }
            #[cfg(feature = "postgres")]
            $crate::DatabaseBackend::Postgres => {
                let __conn: String = $url;
                let $db = ::std::sync::Arc::new($crate::PostgresDb::new(&__conn).await?);
                $body
            }
            #[cfg(feature = "mariadb")]
            $crate::DatabaseBackend::Mariadb => {
                let __conn: String = $url;
                let $db = ::std::sync::Arc::new($crate::MariaDb::new(&__conn).await?);
                $body
            }
            other => {
                return Err(format!(
                    "database backend '{other:?}' is not compiled into this binary"
                )
                .into());
            }
        }
    };
}

#[cfg(test)]
mod lib_tests;

#[cfg(test)]
mod database_backend_tests;
