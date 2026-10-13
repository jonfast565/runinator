use super::*;

#[test]
fn personal_binds_only_to_loopback() {
    assert_eq!(
        bind_address(OperatingProfile::Personal, 8080),
        SocketAddr::from(([127, 0, 0, 1], 8080))
    );
}

#[test]
fn collaborative_profiles_bind_to_the_network_edge() {
    for profile in [OperatingProfile::Team, OperatingProfile::Distributed] {
        assert_eq!(
            bind_address(profile, 8080),
            SocketAddr::from(([0, 0, 0, 0], 8080))
        );
    }
}

#[tokio::test]
async fn steady_profile_keeps_connections_open_beyond_the_drain_timeout() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let policy = Arc::new(RuntimePolicy::new(
        OperatingProfile::Personal,
        runinator_models::licensing::LicenseStatus::personal(),
    ));
    let router = Router::new().route("/", axum::routing::get(|| async { "healthy" }));
    let server = tokio::spawn(serve(Some(listener), address.port(), router, policy));
    let mut connection = tokio::net::TcpStream::connect(address).await.unwrap();
    let mut response = [0u8; 1024];
    for round in 0..2 {
        connection
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let size = tokio::time::timeout(Duration::from_secs(2), connection.read(&mut response))
            .await
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&response[..size]).contains("healthy"));
        if round == 0 {
            tokio::time::sleep(EDGE_DRAIN_TIMEOUT + Duration::from_secs(1)).await;
        }
    }
    server.abort();
    let _ = server.await;
}
