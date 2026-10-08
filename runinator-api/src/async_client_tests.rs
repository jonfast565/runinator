//! API circuit rejection, failure classification, and recovery.
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
};

use super::*;

fn status_server(statuses: Vec<u16>) -> (String, Arc<AtomicUsize>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let server_calls = calls.clone();
    let task = thread::spawn(move || {
        for status in statuses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            server_calls.fetch_add(1, Ordering::SeqCst);
            let reason = if status == 200 { "OK" } else { "Test Failure" };
            let body = if status == 200 { "{}" } else { "failure" };
            write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (format!("http://{address}"), calls, task)
}

#[test]
fn response_handling_preserves_success_bodies_and_http_error_context() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (base_url, _, server) = status_server(vec![200, 409]);
        let client = Client::new();
        let url = Url::parse(&format!("{base_url}/response?key=value")).unwrap();
        let response = client.get(url.clone()).send().await.unwrap();
        let response =
            AsyncApiClient::<crate::StaticLocator>::handle_response(url.clone(), response)
                .await
                .unwrap();
        assert_eq!(response.text().await.unwrap(), "{}");

        let response = client.get(url.clone()).send().await.unwrap();
        let error = AsyncApiClient::<crate::StaticLocator>::handle_response(url.clone(), response)
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            ApiError::Http { status, url: error_url, message }
                if status == reqwest::StatusCode::CONFLICT
                    && error_url == url && message == "failure"
        ));
        server.join().unwrap();
    });
}

#[test]
fn transient_upstream_failures_open_without_an_extra_network_call_and_a_probe_recovers() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (base_url, calls, server) = status_server(vec![500, 500, 200]);
        let client = AsyncApiClient {
            client: Client::new(),
            circuit: ApiCircuit::new(true, 2, Duration::from_millis(1)),
            locator: crate::locator::StaticLocator::new(base_url.clone()),
        };

        for _ in 0..2 {
            let response = client
                .send(client.client.get(format!("{base_url}/failing")))
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                reqwest::StatusCode::INTERNAL_SERVER_ERROR
            );
        }
        let error = client
            .send(client.client.get(format!("{base_url}/skipped")))
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            ApiError::CircuitOpen {
                retry_after_seconds: 1,
                ..
            }
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 2);

        tokio::time::sleep(Duration::from_millis(5)).await;
        let response = client
            .send(client.client.get(format!("{base_url}/probe")))
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        server.join().unwrap();
    });
}

#[test]
fn ordinary_upstream_4xx_responses_do_not_open_the_api_circuit() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (base_url, calls, server) = status_server(vec![400, 400, 400]);
        let client = AsyncApiClient {
            client: Client::new(),
            circuit: ApiCircuit::new(true, 2, Duration::from_secs(1)),
            locator: crate::locator::StaticLocator::new(base_url.clone()),
        };
        for _ in 0..3 {
            let response = client
                .send(client.client.get(format!("{base_url}/client-error")))
                .await
                .unwrap();
            assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        server.join().unwrap();
    });
}
