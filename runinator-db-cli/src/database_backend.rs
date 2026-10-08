use clap::ValueEnum;

/// database backend selected by a CLI flag (also reads `RUNINATOR_DATABASE`).
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum DatabaseBackend {
    Sqlite,
    Postgres,
    /// MariaDB, using its MySQL-compatible wire protocol.
    Mariadb,
}

impl DatabaseBackend {
    /// Stable backend label for logs and replica metadata.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sqlite => "sqlite",
            Self::Postgres => "postgres",
            Self::Mariadb => "mariadb",
        }
    }
}
