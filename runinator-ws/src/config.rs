use std::path::PathBuf;

use clap::Parser;
use runinator_broker::DEFAULT_BROKER_RELAY_PATH;
use runinator_db_cli::DatabaseBackend;

#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
pub(crate) struct CliArgs {
    /// Operating profile for split services. This binary supports distributed mode only.
    #[arg(
        long,
        env = "RUNINATOR_OPERATING_PROFILE",
        default_value = "distributed"
    )]
    pub profile: String,
    /// Maximum logical workspace bytes, including named results and sparse holes.
    #[arg(long, env = "RUNINATOR_WORKSPACE_MAX_BYTES", default_value_t = 128 * 1024 * 1024 * 1024, value_parser = clap::value_parser!(u64).range(1..))]
    pub workspace_max_bytes: u64,
    /// Maximum directory entries, including aliases, excluding the root.
    #[arg(long, env = "RUNINATOR_WORKSPACE_MAX_ENTRIES", default_value_t = 100_000, value_parser = clap::value_parser!(u64).range(1..))]
    pub workspace_max_entries: u64,
    /// Maximum canonical JSON bytes in named results.
    #[arg(long, env = "RUNINATOR_WORKSPACE_MAX_RESULTS_BYTES", default_value_t = 16 * 1024 * 1024, value_parser = clap::value_parser!(u64).range(1..))]
    pub workspace_max_results_bytes: u64,

    /// Show a local full-screen runtime dashboard instead of streaming logs to stdout.
    #[arg(long, env = "RUNINATOR_TUI", default_value_t = false)]
    pub tui: bool,

    /// Webservice port to bind to, defaults to 8080
    #[arg(long, env = "RUNINATOR_PORT", default_value_t = 8080)]
    pub port: u16,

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

    /// Address to bind the gossip socket for service discovery
    #[arg(long, default_value = "0.0.0.0")]
    pub gossip_bind: String,

    /// UDP port used for service discovery gossip.
    #[arg(long, default_value_t = 5000)]
    pub gossip_port: u16,

    /// Additional gossip targets as host:port, comma separated
    #[arg(long, value_delimiter = ',', default_value = "")]
    pub gossip_targets: Vec<String>,

    /// Disable gossip advertisements for environments with deterministic service DNS
    #[arg(long)]
    pub disable_gossip: bool,

    /// Address advertised to other services (e.g. public IP or pod IP)
    #[arg(long, default_value = "127.0.0.1")]
    pub announce_address: String,

    /// Base path advertised to other services
    #[arg(long, default_value = "/")]
    pub announce_base_path: String,

    /// externally reachable scheme advertised to LAN discovery clients.
    #[arg(long, env = "RUNINATOR_ANNOUNCE_SCHEME", default_value = "http")]
    pub announce_scheme: String,

    /// WS relay path advertised to agents.
    #[arg(
        long,
        env = "RUNINATOR_ANNOUNCE_RELAY_PATH",
        default_value = "/ws/broker"
    )]
    pub announce_relay_path: String,

    /// stable cluster identity used to bind discovery to enrollment. when omitted it is derived
    /// from the advertised URL; configure it explicitly when public and LAN URLs differ.
    #[arg(long, env = "RUNINATOR_CLUSTER_ID")]
    pub cluster_id: Option<uuid::Uuid>,

    /// optional SHA-256 SPKI pin advertised for self-signed LAN TLS.
    #[arg(long, env = "RUNINATOR_ANNOUNCE_SPKI_PIN")]
    pub announce_spki_pin: Option<String>,

    /// Seconds between gossip announcements
    #[arg(long, default_value_t = 5)]
    pub gossip_interval_seconds: u64,

    /// Broker backend used for workflow control messages
    #[arg(long, default_value = "tcp")]
    pub broker_backend: String,

    /// Broker endpoint used for workflow control messages
    #[arg(long, default_value = "127.0.0.1:7070")]
    pub broker_endpoint: String,

    /// How this replica reaches the broker: `direct` (the configured backend) or `relay`
    /// (through another web service's authenticated WebSocket endpoint).
    #[arg(long, env = "RUNINATOR_BROKER_MODE", default_value = "direct")]
    pub broker_mode: String,

    /// Web-service base URL used only with `--broker-mode relay`.
    #[arg(long, env = "RUNINATOR_SERVICE_URL")]
    pub service_url: Option<String>,

    /// Bearer credential for the upstream WebSocket relay, used only with `--broker-mode relay`.
    #[arg(long, env = "RUNINATOR_API_KEY")]
    pub api_key: Option<String>,

    /// Upstream relay path relative to `--service-url`; override during a staged endpoint migration.
    #[arg(
        long,
        env = "RUNINATOR_BROKER_RELAY_PATH",
        default_value = DEFAULT_BROKER_RELAY_PATH
    )]
    pub broker_relay_path: String,

    /// Kafka effect topic or RabbitMQ effect queue used by direct broker backends
    #[arg(long, default_value = "runinator.effects")]
    pub broker_effect_topic: String,

    /// Kafka infrastructure-effect topic or RabbitMQ queue used by direct broker backends
    #[arg(long, default_value = "runinator.effects.infrastructure")]
    pub broker_infrastructure_effect_topic: String,

    /// Kafka control topic or RabbitMQ control queue used by direct broker backends
    #[arg(long, default_value = "runinator.control")]
    pub broker_control_topic: String,

    /// Kafka agent topic or RabbitMQ per-replica queue prefix used by direct broker backends
    #[arg(long, default_value = "runinator.agent")]
    pub broker_agent_topic: String,

    /// Kafka effect-result topic or RabbitMQ effect-result queue used by direct broker backends
    #[arg(long, default_value = "runinator.effect-results")]
    pub broker_effect_result_topic: String,

    /// Kafka wake topic or RabbitMQ wake queue used by direct broker backends. the engine publishes
    /// a timer wake here for every effect due in the future; it must match the waker's.
    #[arg(long, default_value = "runinator.wake")]
    pub broker_wake_topic: String,

    /// Kafka ingress topic or RabbitMQ ingress queue used by direct broker backends. the engine is
    /// the sole consumer; it must match the waker's and the worker's.
    #[arg(long, default_value = "runinator.ingress")]
    pub broker_ingress_topic: String,

    /// Kafka/RabbitMQ client id used by direct broker backends
    #[arg(long, default_value = "runinator-ws")]
    pub broker_client_id: String,

    /// Stable address advertised to the replica list; in Kubernetes this is the pod's headless-service DNS
    /// name so it stays resolvable across IP churn.
    #[arg(long, default_value = "")]
    pub advertise_host: String,

    /// Stable instance id advertised to the replica list. In Kubernetes this should be the pod name.
    #[arg(long, env = "RUNINATOR_INSTANCE_ID")]
    pub instance_id: Option<String>,

    /// Require authentication on the HTTP API. Distributed mode requires this to remain enabled.
    #[arg(long, env = "RUNINATOR_AUTH_ENABLED", default_value_t = true)]
    pub auth_enabled: bool,

    /// Exact browser origins allowed to call the API directly. The hosted Command Center is
    /// same-origin through its reverse proxy; defaults cover the Tauri shell and local Vite dev.
    #[arg(
        long,
        env = "RUNINATOR_CORS_ALLOWED_ORIGINS",
        value_delimiter = ',',
        default_value = "tauri://localhost,http://tauri.localhost,https://tauri.localhost,http://localhost:5173,http://127.0.0.1:5173"
    )]
    pub cors_allowed_origins: Vec<String>,

    /// Access-token lifetime in seconds (default 1 hour).
    #[arg(
        long,
        env = "RUNINATOR_AUTH_ACCESS_TTL_SECONDS",
        default_value_t = 3600
    )]
    pub auth_access_ttl_seconds: i64,

    /// Refresh-token lifetime in seconds (default 14 days).
    #[arg(
        long,
        env = "RUNINATOR_AUTH_REFRESH_TTL_SECONDS",
        default_value_t = 1_209_600
    )]
    pub auth_refresh_ttl_seconds: i64,

    /// Enable per-principal/per-IP rate limiting on the HTTP API. On by default; set to false to
    /// disable. The unauthenticated auth endpoints carry a separate, always-on brute-force throttle.
    #[arg(long, env = "RUNINATOR_RATE_LIMIT_ENABLED", default_value_t = true)]
    pub rate_limit_enabled: bool,

    /// Sustained requests per second allowed per principal/IP (token-bucket refill rate).
    #[arg(long, env = "RUNINATOR_RATE_LIMIT_RPS", default_value_t = 50.0)]
    pub rate_limit_rps: f64,

    /// Maximum burst capacity per principal/IP (token-bucket size).
    #[arg(long, env = "RUNINATOR_RATE_LIMIT_BURST", default_value_t = 100.0)]
    pub rate_limit_burst: f64,

    /// Enable per-route-family circuit breakers for the HTTP API. Each web-service replica keeps
    /// its own in-memory state so an unhealthy family fails fast without suppressing unrelated API
    /// traffic on that replica.
    #[arg(
        long,
        env = "RUNINATOR_CIRCUIT_BREAKER_ENABLED",
        default_value_t = true
    )]
    pub circuit_breaker_enabled: bool,

    /// Failure-rate fraction (0 through 1) that opens an inbound route-family circuit.
    #[arg(
        long,
        env = "RUNINATOR_CIRCUIT_BREAKER_FAILURE_RATE_THRESHOLD",
        default_value_t = 0.5
    )]
    pub circuit_breaker_failure_rate_threshold: f64,

    /// Minimum handler calls before the inbound circuit evaluates its failure rate.
    #[arg(
        long,
        env = "RUNINATOR_CIRCUIT_BREAKER_MINIMUM_CALLS",
        default_value_t = 20
    )]
    pub circuit_breaker_minimum_calls: usize,

    /// Number of calls retained by an inbound circuit's rolling sample.
    #[arg(
        long,
        env = "RUNINATOR_CIRCUIT_BREAKER_WINDOW_SIZE",
        default_value_t = 100
    )]
    pub circuit_breaker_window_size: usize,

    /// Seconds an inbound circuit remains open before one recovery probe is permitted.
    #[arg(
        long,
        env = "RUNINATOR_CIRCUIT_BREAKER_COOLDOWN_SECONDS",
        default_value_t = 30
    )]
    pub circuit_breaker_cooldown_seconds: u64,

    /// Enable global overload protection (a concurrency cap + per-request timeout) on the HTTP API.
    /// On by default; set to false to disable both the concurrency limit and the request timeout.
    #[arg(
        long,
        env = "RUNINATOR_OVERLOAD_PROTECTION_ENABLED",
        default_value_t = true
    )]
    pub overload_protection_enabled: bool,

    /// Maximum HTTP requests processed concurrently before excess load is shed with 503.
    #[arg(long, env = "RUNINATOR_MAX_CONCURRENT_REQUESTS", default_value_t = 512)]
    pub max_concurrent_requests: usize,

    /// Per-request wall-clock timeout in seconds; a slower handler is aborted with 408.
    #[arg(long, env = "RUNINATOR_REQUEST_TIMEOUT_SECONDS", default_value_t = 30)]
    pub request_timeout_seconds: u64,

    /// Run the durable orchestration engine (VM driver, wake/trigger/effect/ingress loops, result
    /// consumer, maintenance backstops) in-process. On by default so the single-process local/dev
    /// stack runs unchanged; set to false when a standalone `runinator-engine-worker` owns the
    /// engine and this replica serves HTTP/WebSocket only.
    #[arg(long, env = "RUNINATOR_WS_RUN_ENGINE", default_value_t = true)]
    pub run_engine: bool,

    /// Maximum ingress deliveries the embedded orchestration engine processes concurrently.
    #[arg(long, env = "RUNINATOR_MAX_CONCURRENT_INGRESS", default_value_t = 16)]
    pub max_concurrent_ingress: usize,
}
