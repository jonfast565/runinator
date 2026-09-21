#[allow(unused_imports)]
use super::*;

#[derive(Clone, Debug)]
pub struct Config {
    pub database: DatabaseBackend,
    pub database_url: String,
    pub archive_dir: PathBuf,
    pub liveness_file: String,
    pub broker_backend: String,
    pub broker_endpoint: String,
    pub broker_mode: String,
    pub service_url: Option<String>,
    pub api_key: Option<String>,
    pub broker_relay_path: String,
    pub broker_effect_topic: String,
    pub broker_infrastructure_effect_topic: String,
    pub broker_control_topic: String,
    pub broker_effect_result_topic: String,
    pub broker_wake_topic: String,
    pub broker_ingress_topic: String,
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
            broker_backend: cli.broker_backend,
            broker_endpoint: cli.broker_endpoint,
            broker_mode: cli.broker_mode,
            service_url: cli.service_url,
            api_key: cli.api_key,
            broker_relay_path: cli.broker_relay_path,
            broker_effect_topic: cli.broker_effect_topic,
            broker_infrastructure_effect_topic: cli.broker_infrastructure_effect_topic,
            broker_control_topic: cli.broker_control_topic,
            broker_effect_result_topic: cli.broker_effect_result_topic,
            broker_wake_topic: cli.broker_wake_topic,
            broker_ingress_topic: cli.broker_ingress_topic,
            broker_client_id: cli.broker_client_id,
            advertise_host: cli.advertise_host.filter(|value| !value.trim().is_empty()),
        })
    }
}
