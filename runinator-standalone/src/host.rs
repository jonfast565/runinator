use std::{net::Ipv4Addr, path::PathBuf, sync::Arc, time::Duration};

use clap::ValueEnum;
use runinator_adapter_client::HttpAdapterHostClient;
use runinator_blob_core::{BlobStore, FsBlobStore, REQUIRED_BUCKETS};
use runinator_broker::{BrokerClientConfig, BrokerConsumerProfile, build_broker_client};
use runinator_broker_core::{Broker, in_memory::InMemoryBroker};
use runinator_database::{BootstrapOptions, bootstrap_database};
use runinator_db_cli::{
    DatabaseBackend, dispatch_database, prepare_sqlite_path, required_database_url,
};
use runinator_engine::BackgroundEngineStore;
use runinator_models::provisioning::NodeSpec;
use runinator_models::replicas::ReplicaKind;
use runinator_platform::errors::SendableError;
use runinator_platform::{env, startup::Shutdown};
use runinator_provisioner::{Provisioner, ProvisionerRegistry};
use runinator_store::DatabaseImpl;
use runinator_worker::{AgentRuntime, NoopObserver};
use runinator_ws::{CorsConfig, ReplicaAdvertisement, WebserverRuntime, run_webserver};
use runinator_ws_middleware::{AuthOptions, CircuitBreakerConfig, OverloadConfig, RateLimitConfig};
use tokio::{net::TcpListener, task::JoinHandle};

use crate::{
    config::{StandaloneConfig, absolute_from, validate_wsl_path},
    provisioner::StandaloneProvisioner,
    runtime_factory::StandaloneRuntimeFactory,
    state::StateTracker,
};

const LOCAL_API_KEY: &str = "localdev.runinator-local-dev-service-key";
const ADAPTER_TOKEN: &str = "localdev.runinator-local-dev-adapter-host-token";

pub async fn run(
    config: StandaloneConfig,
    tracker: StateTracker,
    shutdown: Shutdown,
) -> Result<(), SendableError> {
    let backend = DatabaseBackend::from_str(&config.database, true)
        .map_err(|error| -> SendableError { error.into() })?;
    #[allow(unused_variables)]
    let sqlite = prepare_sqlite_path(config.sqlite_path.clone()).await?;
    #[allow(unused_variables)]
    let url = match backend {
        DatabaseBackend::Sqlite => String::new(),
        DatabaseBackend::Postgres | DatabaseBackend::Mariadb => {
            required_database_url(config.database_url.clone())?
        }
    };
    let bootstrap_admin = if config.profile.authentication_required() {
        std::env::var("RUNINATOR_AUTH_BOOTSTRAP_ADMIN").ok()
    } else {
        None
    };
    dispatch_database!(backend, sqlite: sqlite, url: url, |db| {
        bootstrap_database(&db, &BootstrapOptions {
            auth_bootstrap_admin: bootstrap_admin.clone(),
            auth_bootstrap_service_api_key: Some(LOCAL_API_KEY.into()),
            auth_bootstrap_service_api_key_name: Some("local-standalone".into()),
            ..Default::default()
        }).await?;
        prepare_operating_profile(db.as_ref(), config.profile, bootstrap_admin.as_deref()).await?;
        run_with_database(db, config, tracker, shutdown).await
    })
}

async fn prepare_operating_profile<T: DatabaseImpl>(
    db: &T,
    profile: runinator_models::operating_profile::OperatingProfile,
    bootstrap_admin: Option<&str>,
) -> Result<(), SendableError> {
    use runinator_models::operating_profile::OperatingProfile;

    let stored = runinator_engine::settings::load_operating_profile_state(db).await?;
    if stored.is_some() {
        return Ok(());
    }
    if profile == OperatingProfile::Personal {
        runinator_engine::settings::save_operating_profile_state(db, profile, false).await?;
        return Ok(());
    }

    let Some(raw_admin) = bootstrap_admin else {
        return Err("team mode requires RUNINATOR_AUTH_BOOTSTRAP_ADMIN=username:password".into());
    };
    let (username, password) = raw_admin
        .split_once(':')
        .filter(|(username, password)| !username.is_empty() && !password.is_empty())
        .ok_or("RUNINATOR_AUTH_BOOTSTRAP_ADMIN must be username:password")?;
    if let Some(user) = db.fetch_user_by_username(username.to_string()).await? {
        let Some(user_id) = user.id else {
            return Err("bootstrap administrator is missing its durable id".into());
        };
        db.set_local_password(user_id, runinator_auth::hash_password(password)?)
            .await?;
    }
    if db.count_users().await? == 0 {
        return Err("team mode requires at least one administrator".into());
    }
    runinator_engine::settings::save_operating_profile_state(db, profile, true).await?;
    Ok(())
}

async fn run_with_database<T>(
    db: Arc<T>,
    config: StandaloneConfig,
    tracker: StateTracker,
    shutdown: Shutdown,
) -> Result<(), SendableError>
where
    T: BackgroundEngineStore + DatabaseImpl + 'static,
{
    let initial_profile = runinator_engine::settings::load_operating_profile_state(db.as_ref())
        .await?
        .map(|state| state.current);
    tracker.set_profile(initial_profile);
    let shutdown_notify = shutdown.notifier();
    let broker_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, config.broker_port)).await?;
    let blob_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, config.blob_port)).await?;
    let adapter_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, config.adapter_port)).await?;

    let memory_broker = InMemoryBroker::new();
    let broker: Arc<dyn Broker> = build_broker_client(
        &broker_config(&config, "runinator-standalone"),
        BrokerConsumerProfile::WorkflowRuntime,
    )
    .await
    .map_err(|error| -> SendableError { Box::new(error) })?;

    let blob_config = runinator_blob::BlobServerConfig::from_env()?;
    let blob_store = FsBlobStore::open(&blob_config.data_dir).await?;
    for bucket in REQUIRED_BUCKETS {
        blob_store.create_bucket(bucket).await?;
    }
    let blob_service = Arc::new(runinator_blob::server::BlobService::new(
        Arc::new(blob_store),
        blob_config,
    ));
    let blobs = runinator_blob::from_env().await?;

    let adapter: Arc<dyn runinator_adapter_client::AdapterPoller> =
        Arc::new(HttpAdapterHostClient::new(
            format!("http://127.0.0.1:{}", config.adapter_port),
            Some(ADAPTER_TOKEN.into()),
        ));
    let factory = Arc::new(StandaloneRuntimeFactory {
        db: db.clone(),
        broker: broker.clone(),
        adapter,
        config: config.clone(),
        tracker: tracker.clone(),
    });
    let provisioner = Arc::new(StandaloneProvisioner::new(factory.clone(), tracker.clone()));
    let registry = Arc::new(ProvisionerRegistry::new(vec![provisioner.clone()]));
    let supervision_task = tokio::spawn(provisioner.clone().supervise(shutdown_notify.clone()));

    let mut services: Vec<(String, JoinHandle<Result<(), String>>)> = Vec::new();
    tracker.starting("broker", "broker");
    services.push((
        "broker".into(),
        tokio::spawn(async move {
            runinator_broker::tcp::server::serve(broker_listener, memory_broker)
                .await
                .map_err(|error| error.to_string())
        }),
    ));
    tracker.running("broker");

    tracker.starting("blob", "blob");
    let blob_shutdown = shutdown_notify.clone();
    services.push((
        "blob".into(),
        tokio::spawn(async move {
            axum::serve(blob_listener, runinator_blob::server::router(blob_service))
                .with_graceful_shutdown(async move { blob_shutdown.notified().await })
                .await
                .map_err(|error| error.to_string())
        }),
    ));
    tracker.running("blob");

    tracker.starting("adapter-host", "adapter");
    let adapter_shutdown = shutdown_notify.clone();
    let plugin_paths = plugin_paths();
    services.push((
        "adapter-host".into(),
        tokio::spawn(async move {
            runinator_adapter_host::serve(
                adapter_listener,
                ADAPTER_TOKEN.into(),
                plugin_paths,
                async move { adapter_shutdown.notified().await },
            )
            .await
            .map_err(|error| error.to_string())
        }),
    ));
    tracker.running("adapter-host");

    tracker.starting("web-service", "webservice");
    let web_shutdown = shutdown_notify.clone();
    let web_config = config.clone();
    let profile_db = db.clone();
    services.push((
        "web-service".into(),
        tokio::spawn(async move {
            run_webserver(WebserverRuntime {
                profile: web_config.profile,
                pool: db,
                notify: web_shutdown,
                port: web_config.api_port,
                listener: None,
                broker,
                blobs,
                advertisement: ReplicaAdvertisement {
                    instance_id: Some("runinator-standalone-web".into()),
                    host: Some("127.0.0.1".into()),
                    attributes: runinator_models::json!({
                        "broker_backend": "tcp",
                        "broker_connection": "standalone",
                        "database_backend": web_config.database,
                    }),
                },
                auth: AuthOptions {
                    enabled: web_config.auth_enabled,
                    ..Default::default()
                },
                cors: CorsConfig::default(),
                rate_limit: RateLimitConfig::default(),
                circuit_breaker: CircuitBreakerConfig::default(),
                overload: OverloadConfig::default(),
                provisioner: Some(registry),
                run_engine: false,
                max_concurrent_ingress: web_config.engine_concurrency,
                workspace_limits: Default::default(),
            })
            .await
            .map_err(|error| error.to_string())
        }),
    ));
    tracker.running("web-service");

    let snapshot_dir = config.state_dir.clone();
    let snapshot_tracker = tracker.clone();
    let snapshot_shutdown = shutdown.clone();
    let snapshot_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        let mut profile_interval = tokio::time::interval(Duration::from_secs(2));
        loop {
            tokio::select! {
                _ = snapshot_shutdown.cancelled() => return,
                _ = interval.tick() => { let _ = snapshot_tracker.write(&snapshot_dir); }
                _ = profile_interval.tick() => {
                    let profile = runinator_engine::settings::load_operating_profile_state(profile_db.as_ref())
                        .await
                        .ok()
                        .flatten()
                        .map(|state| state.current);
                    snapshot_tracker.set_profile(profile);
                }
            }
        }
    });

    // replicas start only once the API answers: a worker polling a dead port trips its client
    // circuit and keeps rejecting work for a cooldown after the API comes up
    let web_service = services.last().map(|(_, task)| task);
    let api_ready = wait_for_api(&config, &tracker, &shutdown, web_service).await;
    let desktop = if shutdown.is_cancelled() || !api_ready {
        None
    } else {
        // import before replica registration starts competing SQLite write transactions.
        start_pack_hooks(&config, &tracker).await;
        provisioner
            .scale(
                ReplicaKind::Background,
                config.engines,
                &NodeSpec::default(),
            )
            .await?;
        provisioner
            .scale(ReplicaKind::Waker, config.wakers, &NodeSpec::default())
            .await?;
        // the single local worker advertises whatever routing labels were configured, so a
        // workspace phase that requires one has something to run on
        let worker_spec = NodeSpec {
            labels: config.worker_labels.clone(),
            ..NodeSpec::default()
        };
        provisioner
            .scale(ReplicaKind::Worker, config.workers, &worker_spec)
            .await?;
        if config.desktop_agent {
            Some(start_desktop_agent(factory.as_ref(), tracker.clone()).await?)
        } else {
            None
        }
    };
    let stop_file = config.state_dir.join("stop");
    let result = loop {
        if stop_file.exists() {
            shutdown.trigger();
            break Ok(());
        }
        if let Some(index) = services.iter().position(|(_, task)| task.is_finished()) {
            let (name, task) = services.swap_remove(index);
            let detail = match task.await {
                Ok(Ok(())) => "returned without an error".to_string(),
                Ok(Err(error)) => error,
                Err(error) => error.to_string(),
            };
            tracker.failed(&name, detail.clone());
            shutdown.trigger();
            break Err(
                format!("standalone singleton '{name}' exited unexpectedly: {detail}").into(),
            );
        }
        tokio::select! {
            _ = shutdown.cancelled() => break Ok(()),
            _ = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
    };

    provisioner.shutdown_all().await;
    if let Some((mut handle, id)) = desktop {
        let _ = handle.stop(Duration::from_secs(35)).await;
        tracker.stopped(&id);
    }
    shutdown.trigger();
    let _ = supervision_task.await;
    for (_, task) in services {
        task.abort();
        let _ = task.await;
    }
    snapshot_task.abort();
    let _ = snapshot_task.await;
    let _ = tracker.write(&config.state_dir);
    result
}

/// Waits while the web service is still bootstrapping, which can take longer than a minute when
/// the builtin catalog and code packages are republished. Returns false when it exited instead.
async fn wait_for_api(
    config: &StandaloneConfig,
    tracker: &StateTracker,
    shutdown: &Shutdown,
    web_service: Option<&JoinHandle<Result<(), String>>>,
) -> bool {
    tracker.starting("api-readiness", "startup-hook");
    let client = reqwest::Client::new();
    let url = format!("http://127.0.0.1:{}/openapi.json", config.api_port);
    loop {
        if client
            .get(&url)
            .send()
            .await
            .is_ok_and(|response| response.status().is_success())
        {
            tracker.running("api-readiness");
            tracker.stopped("api-readiness");
            return true;
        }
        if web_service.is_none_or(|task| task.is_finished()) {
            tracker.failed(
                "api-readiness",
                format!("web service exited before becoming ready at {url}"),
            );
            return false;
        }
        tokio::select! {
            _ = shutdown.cancelled() => return false,
            _ = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
    }
}

async fn start_desktop_agent<T>(
    factory: &StandaloneRuntimeFactory<T>,
    tracker: StateTracker,
) -> Result<(runinator_worker::AgentHandle, String), SendableError>
where
    T: BackgroundEngineStore + 'static,
{
    let id = "desktop-agent-headless".to_string();
    tracker.starting(&id, "worker");
    let mut runtime = factory.desktop_worker_config(&id)?;
    let node_dir = runinator_platform::app_data::app_data_path("standalone/nodes/desktop")?;
    std::fs::create_dir_all(&node_dir)?;
    runtime.credential_file = node_dir.join("credential.json");
    runtime.outbox_file = node_dir.join("result-outbox.jsonl");
    runtime.liveness_file.clear();
    runinator_worker::prepare_agent_credentials(&mut runtime).await?;
    let handle = AgentRuntime::start(runtime, Arc::new(NoopObserver))?;
    tracker.running(&id);
    Ok((handle, id))
}

async fn start_pack_hooks(config: &StandaloneConfig, tracker: &StateTracker) {
    if config.packs.is_empty() {
        return;
    }
    tracker.starting("pack-import", "startup-hook");
    for pack in &config.packs {
        let executable = config
            .ctl_path
            .clone()
            .or_else(|| sibling_executable("runinatorctl"));
        let Some(executable) = executable else {
            tracker.failed(
                "pack-import",
                "runinatorctl was not found beside runinator-standalone; set --ctl-path or RUNINATOR_STANDALONE_CTL_PATH",
            );
            return;
        };
        if !executable.is_file() {
            tracker.failed(
                "pack-import",
                format!(
                    "runinatorctl executable was not found at {}",
                    executable.display()
                ),
            );
            return;
        }
        if !pack.exists() {
            tracker.failed(
                "pack-import",
                format!("pack path was not found at {}", pack.display()),
            );
            return;
        }
        let mut command = tokio::process::Command::new(&executable);
        command
            .env("RUNINATOR_API_KEY", LOCAL_API_KEY)
            .arg("--api-base-url")
            .arg(format!("http://127.0.0.1:{}/", config.api_port))
            .args(["workflows", "apply"])
            .arg(pack);
        match command.output().await {
            Ok(output) if output.status.success() => {
                let stdout = bounded_output(&output.stdout);
                if !stdout.is_empty() {
                    tracing::info!(pack = %pack.display(), output = %stdout, "startup pack import completed");
                    runinator_tui::log_line(format!("pack import {}: {stdout}", pack.display()));
                }
            }
            Ok(output) => {
                let stdout = bounded_output(&output.stdout);
                let stderr = bounded_output(&output.stderr);
                let combined = [stdout, stderr]
                    .into_iter()
                    .filter(|value| !value.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                let detail = if combined.is_empty() {
                    format!(
                        "workflow import for {} exited with {}",
                        pack.display(),
                        output.status
                    )
                } else {
                    format!(
                        "workflow import for {} exited with {}: {combined}",
                        pack.display(),
                        output.status
                    )
                };
                tracing::error!(pack = %pack.display(), error = %detail, "startup pack import failed");
                runinator_tui::log_line(detail.clone());
                tracker.failed("pack-import", detail);
                return;
            }
            Err(error) => {
                tracker.failed(
                    "pack-import",
                    format!(
                        "failed to execute {} for pack {}: {error}",
                        executable.display(),
                        pack.display()
                    ),
                );
                return;
            }
        }
    }
    tracker.running("pack-import");
    tracker.stopped("pack-import");
}

fn bounded_output(bytes: &[u8]) -> String {
    const LIMIT: usize = 8 * 1024;
    let start = bytes.len().saturating_sub(LIMIT);
    String::from_utf8_lossy(&bytes[start..]).trim().to_string()
}

fn sibling_executable(name: &str) -> Option<PathBuf> {
    let mut path = std::env::current_exe().ok()?;
    path.set_file_name(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.into()
    });
    path.exists().then_some(path)
}

fn broker_config(config: &StandaloneConfig, client_id: &str) -> BrokerClientConfig {
    BrokerClientConfig {
        backend: "tcp".into(),
        endpoint: format!("127.0.0.1:{}", config.broker_port),
        control_topic: "runinator.control".into(),
        agent_topic: Some("runinator.agent".into()),
        effect_topic: "runinator.effects".into(),
        infrastructure_effect_topic: "runinator.effects.infrastructure".into(),
        effect_result_topic: "runinator.effect-results".into(),
        client_id: client_id.into(),
        relay_credential: None,
        wake_topic: Some("runinator.wake".into()),
        ingress_topic: Some("runinator.ingress".into()),
    }
}

fn plugin_paths() -> Vec<PathBuf> {
    env::paths("RUNINATOR_ADAPTER_PLUGIN_PATHS")
}

pub fn configure_environment(config: &StandaloneConfig) -> Result<(), SendableError> {
    let child = std::env::current_exe()?;
    let invoking_dir = std::env::current_dir()?;
    let local_files_source =
        env::path("RUNINATOR_LOCAL_FILES_ROOT").unwrap_or_else(|| PathBuf::from("."));
    validate_wsl_path(&local_files_source)?;
    let local_files_root = absolute_from(&invoking_dir, local_files_source);
    let blob_dir = config.state_dir.join("blobs");
    // safety: configuration is applied before the standalone multithreaded runtime starts.
    unsafe {
        std::env::set_var(
            "RUNINATOR_STANDALONE_DASHBOARD_PATH",
            config.state_dir.join("dashboard.json"),
        );
        std::env::set_var("RUNINATOR_ADAPTER_CHILD_EXE", child);
        std::env::set_var(
            "RUNINATOR_ADAPTER_HOST_URL",
            format!("http://127.0.0.1:{}", config.adapter_port),
        );
        std::env::set_var("RUNINATOR_ADAPTER_HOST_TOKEN", ADAPTER_TOKEN);
        std::env::set_var(
            "RUNINATOR_BLOB_ADDR",
            format!("127.0.0.1:{}", config.blob_port),
        );
        std::env::set_var(
            "RUNINATOR_BLOB_ENDPOINT",
            format!("http://127.0.0.1:{}/", config.blob_port),
        );
        std::env::set_var("RUNINATOR_BLOB_DATA_DIR", blob_dir);
        std::env::set_var("RUNINATOR_BLOB_ALLOW_ANONYMOUS", "true");
        std::env::set_var(
            "RUNINATOR_SERVICE_URL",
            format!("http://127.0.0.1:{}/", config.api_port),
        );
        std::env::set_var("RUNINATOR_API_KEY", LOCAL_API_KEY);
        std::env::set_var("RUNINATOR_LOCAL_FILES_ROOT", local_files_root);
    }
    Ok(())
}
