#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone)]
pub struct Config {
    pub tui: bool,
    pub dll_paths: Vec<String>,
    /// Plain transport configuration shared with the desktop agent.
    pub broker: runinator_broker::BrokerClientConfig,
    pub broker_relay_path: String,
    /// Direct uses the configured backend; relay reaches it through the authenticated service.
    pub broker_mode: BrokerMode,
    pub broker_consumer_id: String,
    pub max_concurrent_actions: usize,
    pub shutdown_grace_seconds: u64,
    /// consecutive reconnect failures tolerated before the worker stops itself; `0` retries forever.
    pub reconnect_max_attempts: u32,
    pub api_base_url: String,
    pub locator_mode: LocatorMode,
    pub gossip_bind: String,
    pub gossip_port: u16,
    pub api_key: Option<String>,
    pub enrollment_token: Option<String>,
    pub worker_id: Uuid,
    pub advertise_host: Option<String>,
    pub liveness_file: String,
    /// routing labels this worker advertises; the engine pins label-targeted effects to a worker
    /// whose labels are a superset of the action's required selector.
    pub labels: BTreeMap<String, String>,
}

impl Config {
    pub(crate) fn broker_client_config(&self) -> runinator_broker::BrokerClientConfig {
        let mut client = self.broker.clone();
        client.relay_credential = self.api_key.clone();
        client
    }

    /// map this worker's CLI config onto the shared agent lifecycle.
    ///
    /// the worker is a general-pool, non-exclusive replica: it takes untargeted work, keeps the
    /// explicitly configured broker consumer id (kafka's shared group depends on it), and does not
    /// publish provider metadata — an in-cluster deployment has many identical workers and the extra
    /// round trips buy nothing.
    pub fn agent_runtime_config(&self) -> Result<AgentRuntimeConfig, SendableError> {
        let (broker, broker_description) = BrokerSelection {
            mode: self.broker_mode,
            service_url: self.api_base_url.clone(),
            client: self.broker_client_config(),
            relay_path: Some(self.broker_relay_path.clone()),
        }
        .resolve()?;

        Ok(AgentRuntimeConfig {
            service_url: self.api_base_url.clone(),
            locator_mode: self.locator_mode,
            gossip_bind: self.gossip_bind.clone(),
            gossip_port: self.gossip_port,
            api_key: self.api_key.clone(),
            enrollment_token: self.enrollment_token.clone(),
            credential_file: app_data::app_data_path("agent/worker-credential.json")
                .unwrap_or_else(|_| std::path::PathBuf::from("worker-credential.json")),
            outbox_file: app_data::app_data_path("agent/worker-result-outbox.jsonl")
                .unwrap_or_else(|_| std::path::PathBuf::from("worker-result-outbox.jsonl")),
            instance_id: self.worker_id.to_string(),
            display_name: Some(format!("worker-{}", self.worker_id)),
            advertise_host: self.advertise_host.clone(),
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
            labels: self.labels.clone(),
            exclusive: false,
            consumer_id: Some(self.broker_consumer_id.clone()),
            attributes: runinator_models::json!({
                "broker_client_id": self.broker.client_id,
                "broker_consumer_id": self.broker_consumer_id,
            }),
            broker,
            broker_description,
            providers: default_provider_factory(),
            publish_providers: false,
            dll_paths: self.dll_paths.clone(),
            max_concurrent_actions: self.max_concurrent_actions,
            shutdown_grace: Duration::from_secs(self.shutdown_grace_seconds),
            use_server_worker_settings: true,
            worker_settings_refresh_interval: Duration::from_secs(5),
            liveness_file: self.liveness_file.clone(),
            heartbeat_interval: DEFAULT_HEARTBEAT_INTERVAL,
            stale_after: Duration::from_secs(30),
            reconnect_max_attempts: self.reconnect_max_attempts,
            sample_telemetry: true,
            directive_handler: std::sync::Arc::new(crate::agent::DefaultDirectiveHandler),
        })
    }
}
