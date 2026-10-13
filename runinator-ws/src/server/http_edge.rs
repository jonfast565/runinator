use std::{
    future::IntoFuture,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::Router;
use runinator_models::operating_profile::OperatingProfile;
use runinator_platform::errors::SendableError;
use runinator_ws_middleware::RuntimePolicy;
use tokio::net::TcpListener;
use tracing::{info, warn};

const EDGE_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) async fn serve(
    initial_listener: Option<TcpListener>,
    port: u16,
    app: Router,
    policy: Arc<RuntimePolicy>,
) -> Result<(), SendableError> {
    let mut initial_listener = initial_listener;
    let mut profiles = policy.subscribe_profile();

    loop {
        let profile = *profiles.borrow_and_update();
        let address = bind_address(profile, port);
        let listener = match initial_listener.take() {
            Some(listener) => {
                validate_listener(&listener, address)?;
                listener
            }
            None => TcpListener::bind(address).await?,
        };
        let bound = listener.local_addr()?;
        info!(profile = profile.as_str(), %bound, "HTTP edge listening");

        let mut reconfigure_profiles = profiles.clone();
        let reconfigure = async move {
            while reconfigure_profiles.changed().await.is_ok() {
                if bind_address(*reconfigure_profiles.borrow_and_update(), port) != address {
                    return;
                }
            }
        };
        let (shutdown, requested) = tokio::sync::oneshot::channel::<()>();
        let server = axum::serve(
            listener,
            app.clone()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = requested.await;
        })
        .into_future();
        tokio::pin!(server);

        tokio::select! {
            result = &mut server => { result?; }
            _ = reconfigure => {
                let _ = shutdown.send(());
                match tokio::time::timeout(EDGE_DRAIN_TIMEOUT, &mut server).await {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => return Err(Box::new(error)),
                    Err(_) => warn!(
                        timeout_seconds = EDGE_DRAIN_TIMEOUT.as_secs(),
                        "HTTP edge drain timed out; closing remaining connections"
                    ),
                }
            }
        }
    }
}

fn bind_address(profile: OperatingProfile, port: u16) -> SocketAddr {
    let ip = match profile {
        OperatingProfile::Personal => IpAddr::V4(Ipv4Addr::LOCALHOST),
        OperatingProfile::Team | OperatingProfile::Distributed => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
    };
    SocketAddr::new(ip, port)
}

fn validate_listener(listener: &TcpListener, expected: SocketAddr) -> Result<(), SendableError> {
    let actual = listener.local_addr()?;
    let port_matches = expected.port() == 0 || actual.port() == expected.port();
    let exposure_matches = if expected.ip().is_loopback() {
        actual.ip().is_loopback()
    } else {
        actual.ip().is_unspecified()
    };
    if port_matches && exposure_matches {
        return Ok(());
    }
    Err(format!("HTTP listener {actual} does not match required profile binding {expected}").into())
}

#[cfg(test)]
#[path = "http_edge_tests.rs"]
mod tests;
