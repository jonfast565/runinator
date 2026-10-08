use std::path::PathBuf;

use clap::Parser;
use runinator_db_cli::DatabaseBackend;

/// Command-line configuration for the standalone engine worker.
/// It mirrors the web service's database and broker options, without the HTTP surface.
#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
pub(crate) struct CliArgs {
    #[command(flatten)]
    pub workspace_limits: runinator_service_bootstrap::WorkspaceLimitsArgs,

    /// Show a local full-screen runtime dashboard instead of streaming logs to stdout.
    #[arg(long, env = "RUNINATOR_TUI", default_value_t = false)]
    pub tui: bool,

    /// Database backend to use. Also reads RUNINATOR_DATABASE.
    #[arg(
        long,
        env = "RUNINATOR_DATABASE",
        value_enum,
        default_value_t = DatabaseBackend::Sqlite
    )]
    pub database: DatabaseBackend,

    /// Path to the SQLite database file (used when --database=sqlite). Also reads RUNINATOR_SQLITE_PATH.
    #[arg(long, env = "RUNINATOR_SQLITE_PATH")]
    pub sqlite_path: Option<PathBuf>,

    /// Connection string for Postgres/MariaDB. Also reads RUNINATOR_DATABASE_URL.
    #[arg(long, env = "RUNINATOR_DATABASE_URL")]
    pub database_url: Option<String>,

    #[command(flatten)]
    pub broker: runinator_broker::BrokerArgs,

    /// Kafka/RabbitMQ client id used by direct broker backends
    #[arg(long, default_value = "runinator-engine-worker")]
    pub broker_client_id: String,

    /// Stable instance id used when this worker claims trigger/action-dispatch rows. In Kubernetes this
    /// should be the pod name; otherwise a random per-process id is generated.
    #[arg(long, env = "RUNINATOR_INSTANCE_ID")]
    pub instance_id: Option<String>,

    /// Maximum ingress deliveries the durable engine processes concurrently.
    #[arg(long, env = "RUNINATOR_MAX_CONCURRENT_INGRESS", default_value_t = 16)]
    pub max_concurrent_ingress: usize,
}
