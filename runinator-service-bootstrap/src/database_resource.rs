use runinator_db_cli::{DatabaseBackend, prepare_sqlite_path, required_database_url};

use crate::{DatabaseRequest, ServerBootstrapError};

/// Resolved database input suitable for concrete, macro-based database dispatch.
#[derive(Debug, Clone)]
pub struct DatabaseResource {
    pub(super) backend: DatabaseBackend,
    pub(super) sqlite_connection: String,
    pub(super) url: String,
}

impl DatabaseResource {
    pub(super) async fn resolve(request: DatabaseRequest) -> Result<Self, ServerBootstrapError> {
        let sqlite_path = match request.sqlite_path {
            Some(path) => path,
            None => runinator_platform::app_data::default_sqlite_path()
                .map_err(ServerBootstrapError::Process)?,
        };
        let sqlite_connection = prepare_sqlite_path(sqlite_path)
            .await
            .map_err(|error| ServerBootstrapError::Database(Box::new(error)))?;
        let url = match request.backend {
            DatabaseBackend::Sqlite => String::new(),
            DatabaseBackend::Postgres | DatabaseBackend::Mariadb => {
                required_database_url(request.database_url)
                    .map_err(ServerBootstrapError::Database)?
            }
        };
        Ok(Self {
            backend: request.backend,
            sqlite_connection,
            url,
        })
    }

    pub fn backend(&self) -> DatabaseBackend {
        self.backend
    }

    pub fn sqlite_connection(&self) -> &str {
        &self.sqlite_connection
    }

    pub fn url(&self) -> &str {
        &self.url
    }
}

#[cfg(test)]
#[path = "database_resource_tests.rs"]
mod database_resource_tests;
