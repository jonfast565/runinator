use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use runinator_broker::{Broker, EmbeddedEngineSignals, UiEventPublisher};
use runinator_database::{load_jwt_secret, load_jwt_secret_previous};
use runinator_models::auth::AuthContext;
use runinator_models::errors::SendableError;
use runinator_models::licensing::LicenseStatus;
use runinator_models::replicas::{
    ReplicaHeartbeatRequest, ReplicaKind, ReplicaRegistrationRequest,
};
use runinator_store::DatabaseImpl;
use tokio::{
    net::TcpListener,
    sync::{Notify, broadcast},
    task::JoinSet,
};
use tracing::{error, info, warn};
use uuid::Uuid;

use runinator_engine::{EngineConfig, run_background_engine, services::ReplicaRegistry};

use crate::event_consumer::{instance_id, run_event_consumer};
use crate::events::{AppEvent, EventBus};
use crate::handlers::catalog::seed_builtin_catalog;
use crate::router::{RouterDependencies, build_router};

pub async fn run_webserver<T: DatabaseImpl>(
    runtime: WebserverRuntime<T>,
) -> Result<(), SendableError> {
    let WebserverRuntime {
        mut profile,
        pool,
        notify,
        port,
        listener,
        broker,
        blobs,
        advertisement,
        auth,
        cors,
        rate_limit,
        circuit_breaker,
        overload,
        provisioner,
        run_engine,
        max_concurrent_ingress,
        workspace_limits,
    } = runtime;
    crate::stability::init_metrics();
    let stored_profile =
        runinator_engine::settings::load_operating_profile_state(pool.as_ref()).await?;
    if profile != runinator_models::operating_profile::OperatingProfile::Distributed
        && let Some(state) = stored_profile
    {
        profile = state.current;
    }
    runinator_engine::settings::save_operating_profile_state(
        pool.as_ref(),
        profile,
        stored_profile.is_some_and(|state| state.ever_collaborative),
    )
    .await?;
    info!("artifact storage backend: {}", blobs.backend());
    seed_builtin_catalog(pool.as_ref()).await?;
    let jwt_secret = load_jwt_secret(pool.as_ref()).await?;
    let jwt_secret_previous = load_jwt_secret_previous(pool.as_ref()).await?;
    if auth.enabled {
        info!("HTTP API authentication is ENABLED");
    } else {
        warn!("HTTP API authentication is DISABLED");
    }
    if jwt_secret_previous.is_some() {
        info!("accepting a previous jwt signing secret (key rotation overlap window is open)");
    }
    info!(
        allowed_origins = cors.allowed_origin_count(),
        "HTTP API CORS policy configured"
    );
    let auth_config = crate::auth::AuthConfig {
        enabled: auth.enabled,
        jwt_secret,
        jwt_secret_previous,
        access_ttl_secs: auth.access_ttl_secs,
        refresh_ttl_secs: auth.refresh_ttl_secs,
    };
    let trusted_keys = std::env::var("RUNINATOR_LICENSE_PUBLIC_KEYS")
        .unwrap_or_else(|_| include_str!("../../licensing/trusted-keys.json").to_string());
    let license_verifier = Arc::new(
        runinator_license::LicenseVerifier::from_json_keys(&trusted_keys)
            .map_err(|error| format!("invalid license public-key set: {error}"))?,
    );
    let license_status =
        if profile == runinator_models::operating_profile::OperatingProfile::Personal {
            LicenseStatus::personal()
        } else {
            let installation_id =
                runinator_engine::settings::load_or_create_license_installation_id(pool.as_ref())
                    .await?;
            match runinator_engine::settings::load_license_token(pool.as_ref()).await? {
                Some(token) => license_verifier
                    .verify(&token, installation_id, chrono::Utc::now())
                    .and_then(|status| {
                        let authorized = status
                            .claims
                            .as_ref()
                            .zip(profile.required_license_tier())
                            .is_some_and(|(claims, required)| {
                                runinator_license::tier_authorizes(claims.tier, required)
                            });
                        authorized
                            .then_some(status)
                            .ok_or_else(|| format!("license tier does not authorize {profile}"))
                    })
                    .unwrap_or_else(|error| {
                        warn!("installed license is invalid: {error}");
                        LicenseStatus::invalid()
                    }),
                None => LicenseStatus::missing(),
            }
        };
    let policy = Arc::new(runinator_ws_middleware::RuntimePolicy::new(
        profile,
        license_status,
    ));
    if let Some(mut transition) =
        runinator_engine::settings::load_profile_transition(pool.as_ref()).await?
    {
        if matches!(
            transition.state,
            runinator_models::operating_profile::ProfileTransitionState::Requested
                | runinator_models::operating_profile::ProfileTransitionState::Preflight
                | runinator_models::operating_profile::ProfileTransitionState::Draining
                | runinator_models::operating_profile::ProfileTransitionState::ReconfiguringEdge
        ) {
            transition.state = runinator_models::operating_profile::ProfileTransitionState::Failed;
            transition.message = Some(format!(
                "the previous transition was interrupted; {} resumed safely",
                profile.as_str()
            ));
            runinator_engine::settings::save_profile_transition(pool.as_ref(), &transition).await?;
        }
        policy.set_transition(Some(transition));
    }
    let (events_tx, _) = broadcast::channel::<AppEvent>(1024);
    let instance = advertisement
        .instance_id
        .clone()
        .unwrap_or_else(instance_id);
    let runtime_id = Uuid::new_v4().to_string();
    let replica_registry = ReplicaRegistry::new(pool.clone());
    let web_replica = replica_registry
        .register(
            ReplicaRegistrationRequest {
                replica_id: None,
                replica_type: ReplicaKind::Webservice,
                instance_id: instance.clone(),
                runtime_id: runtime_id.clone(),
                display_name: Some(instance.clone()),
                host: advertisement.host.clone(),
                port: Some(port),
                base_path: Some("/".into()),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
                attributes:
                    runinator_observability::resource_telemetry::attributes_with_host_metadata(
                        &advertisement.attributes,
                    ),
            },
            None,
            // the web service registering its own replica at startup, not an external caller.
            &AuthContext::disabled_platform_admin(),
        )
        .await?;
    let heartbeat_registry = replica_registry.clone();
    let heartbeat_notify = notify.clone();
    let heartbeat_runtime_id = runtime_id.clone();
    let heartbeat_instance = instance.clone();
    let heartbeat_host = advertisement.host.clone();
    let heartbeat_attributes = advertisement.attributes.clone();
    let heartbeat_telemetry =
        std::sync::Arc::new(runinator_observability::resource_telemetry::TelemetryCollector::new());
    // every long-lived loop runs in this set so an unexpected exit (panic or early return) is
    // observed at the join below instead of silently leaving a dead loop behind.
    let mut background: JoinSet<()> = JoinSet::new();
    background.spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            tokio::select! {
                _ = heartbeat_notify.notified() => {
                    let _ = heartbeat_registry
                        .mark_offline(web_replica.replica_id, heartbeat_runtime_id.clone())
                        .await;
                    return;
                }
                _ = ticker.tick() => {
                    let attributes = runinator_observability::resource_telemetry::attributes_with_telemetry(
                        &heartbeat_attributes,
                        heartbeat_telemetry.as_ref(),
                    );
                    let _ = heartbeat_registry.heartbeat(
                        web_replica.replica_id,
                        ReplicaHeartbeatRequest {
                            runtime_id: heartbeat_runtime_id.clone(),
                            display_name: Some(heartbeat_instance.clone()),
                            host: heartbeat_host.clone(),
                            port: Some(port),
                            base_path: Some("/".into()),
                            attributes,
                        },
                        None,
                    ).await;
                }
            }
        }
    });
    // The broker-backed UI-event publisher is shared by HTTP handlers and the embedded engine. The
    // local signals are deliberately separate and exist only for the embedded deployment shape.
    let publisher = UiEventPublisher::new(broker.clone());
    let local_engine_signals = run_engine.then(EmbeddedEngineSignals::new);
    let bus = EventBus::from_publisher(events_tx.clone(), publisher.clone())
        .with_embedded_engine_signals(local_engine_signals.clone());
    // every replica consumes the broker fan-out events channel so its WebSocket clients see events
    // emitted by any replica or a standalone engine worker, regardless of who did the work.
    background.spawn(run_event_consumer(
        broker.clone(),
        events_tx.clone(),
        instance.clone(),
        notify.clone(),
    ));
    background.spawn(runinator_engine::services::run_workspace_storage_cleanup(
        Arc::new(runinator_engine::services::WorkspaceService::new(
            pool.clone(),
            blobs.clone(),
        )),
        notify.clone(),
    ));
    background.spawn(runinator_engine::services::run_workspace_transfers(
        Arc::new(
            runinator_engine::services::WorkspaceService::new(pool.clone(), blobs.clone())
                .with_limits(workspace_limits),
        ),
        notify.clone(),
    ));
    // run the durable orchestration engine in-process unless a standalone engine worker owns it.
    // the engine publishes UI events onto the broker; this replica's event consumer above fans them
    // out to WebSocket clients either way.
    if run_engine {
        info!("embedding the background orchestration engine in-process");
        let engine_pool = pool.clone();
        let engine_broker = broker.clone();
        let engine_instance = instance.clone();
        let engine_shutdown = notify.clone();
        background.spawn(async move {
            // run_background_engine drives its own shutdown on internal loop failure, so a returned
            // err has already notified `notify`; returning here surfaces the exit to the join below.
            if let Err(err) = run_background_engine(
                engine_pool,
                engine_broker,
                publisher,
                local_engine_signals,
                engine_instance,
                EngineConfig {
                    max_concurrent_ingress,
                    workspace_limits,
                },
                engine_shutdown,
            )
            .await
            {
                error!("in-process background engine exited: {err}");
            }
        });
    } else {
        info!(
            "background orchestration engine is DISABLED in-process; a standalone \
             runinator-engine-worker must run it"
        );
    }
    if rate_limit.enabled {
        info!(
            requests_per_second = rate_limit.requests_per_second,
            burst = rate_limit.burst,
            "HTTP API rate limiting is ENABLED"
        );
    }
    if circuit_breaker.enabled {
        info!(
            failure_rate_threshold = circuit_breaker.failure_rate_threshold,
            minimum_number_of_calls = circuit_breaker.minimum_number_of_calls,
            sliding_window_size = circuit_breaker.sliding_window_size,
            cooldown_seconds = circuit_breaker.cooldown.as_secs(),
            "HTTP API circuit breakers are ENABLED"
        );
    }
    if overload.enabled {
        info!(
            max_concurrent_requests = overload.max_concurrent_requests,
            request_timeout_seconds = overload.request_timeout.as_secs(),
            "HTTP API overload protection is ENABLED"
        );
    }
    let provisioner = provisioner.unwrap_or_else(|| {
        Arc::new(runinator_provisioner::build_registry(
            crate::provisioner_config::from_env(),
        ))
    });
    if !provisioner.is_empty() {
        info!("on-demand node provisioning is ENABLED");
    }
    let app = build_router(RouterDependencies {
        policy,
        license_verifier,
        workspace_limits,
        pool,
        events: bus,
        broker,
        blobs,
        provisioner,
        auth: auth_config,
        cors,
        rate_limit,
        circuit_breaker,
        overload,
    });
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port);
    let listener = match listener {
        Some(listener) => listener,
        None => TcpListener::bind(addr).await?,
    };
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    );
    info!("Webserver started at {}:{}", addr.ip(), addr.port());

    tokio::select! {
        // graceful shutdown is checked first so normal teardown is never misreported as a loop
        // failure when a background task also winds down on the same notification.
        biased;
        _ = notify.notified() => {
            info!("Shutting down web server...");
            background.shutdown().await;
            Ok(())
        }
        result = server => {
            background.shutdown().await;
            if let Err(err) = result {
                error!("webserver error: {}", err);
                return Err(Box::new(err));
            }
            Ok(())
        }
        Some(joined) = background.join_next() => {
            // a long-lived loop only ends on its own via a panic or an early return, both of which
            // leave the orchestrator degraded. fail the whole replica so it restarts and resumes from
            // durable state rather than running on with a silently dead loop.
            match &joined {
                Err(err) if err.is_panic() => {
                    error!("background orchestration loop panicked; shutting down replica: {err}");
                }
                Err(err) => {
                    error!("background orchestration loop aborted; shutting down replica: {err}");
                }
                Ok(()) => {
                    error!("background orchestration loop exited unexpectedly; shutting down replica");
                }
            }
            crate::stability::record_background_loop_failure();
            notify.notify_waiters();
            background.shutdown().await;
            Err(runinator_engine::errors::BACKGROUND_LOOP_EXITED.bare())
        }
    }
}

mod replica_advertisement;
pub use replica_advertisement::ReplicaAdvertisement;

mod webserver_runtime;
pub use webserver_runtime::WebserverRuntime;
