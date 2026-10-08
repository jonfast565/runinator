#[allow(unused_imports)]
use super::*;

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about = "Archive and delete old Runinator database rows."
)]
pub struct Cli {
    #[arg(long, env = "RUNINATOR_DATABASE", value_enum)]
    pub database: DatabaseBackend,

    #[arg(long, env = "RUNINATOR_DATABASE_URL")]
    pub database_url: Option<String>,

    #[arg(
        long,
        env = "RUNINATOR_ARCHIVE_DIR",
        default_value = "/var/lib/runinator/archive"
    )]
    pub archive_dir: PathBuf,

    /// File touched every 30 seconds for the Kubernetes exec probe.
    #[arg(
        long,
        env = "RUNINATOR_ARCHIVER_LIVENESS_FILE",
        default_value = "/tmp/runinator-archiver-liveness"
    )]
    pub liveness_file: String,

    #[command(flatten)]
    pub broker: runinator_broker::BrokerArgs,

    #[arg(long, default_value = "runinator-archiver")]
    pub broker_client_id: String,

    /// Stable address advertised to the replica list. In Kubernetes, this is the pod's DNS name.
    #[arg(long, env = "RUNINATOR_ADVERTISE_HOST")]
    pub advertise_host: Option<String>,
}
