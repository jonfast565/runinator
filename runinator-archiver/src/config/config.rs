#[allow(unused_imports)]
use super::*;

#[derive(Clone, Debug)]
pub struct Config {
    pub database: DatabaseBackend,
    pub database_url: String,
    pub archive_dir: PathBuf,
    pub liveness_file: String,
    pub broker: runinator_broker::BrokerArgs,
    pub broker_client_id: String,
    pub advertise_host: Option<String>,
}

impl Config {
    pub fn from_cli(cli: Cli) -> Result<Self, SendableError> {
        let database_url = cli
            .database_url
            .or_else(|| runinator_platform::env::string("DATABASE_URL"))
            .ok_or_else(|| -> SendableError {
                "missing connection string: pass --database-url or set RUNINATOR_DATABASE_URL"
                    .into()
            })?;
        Ok(Self {
            database: cli.database,
            database_url,
            archive_dir: cli.archive_dir,
            liveness_file: cli.liveness_file,
            broker: cli.broker,
            broker_client_id: cli.broker_client_id,
            advertise_host: cli.advertise_host.filter(|value| !value.trim().is_empty()),
        })
    }
}
