use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

fn fixture(body: &'static str) -> (Url, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}/echo", listener.local_addr().unwrap())).unwrap();
    let task = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0; 1024];
        let mut expected = None;
        loop {
            let count = stream.read(&mut buffer).unwrap();
            if count == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..count]);
            if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&bytes[..end]);
                let length = headers
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length: ")
                            .map(str::to_owned)
                    })
                    .map(|length| length.parse::<usize>().unwrap())
                    .unwrap_or(0);
                expected = Some(end + 4 + length);
            }
            if expected.is_some_and(|expected| bytes.len() >= expected) {
                break;
            }
        }
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
        String::from_utf8(bytes).unwrap()
    });
    (url, task)
}

#[test]
fn async_and_blocking_requests_preserve_query_headers_body_and_status() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    for body in [
        RequestBody::Json(serde_json::json!({"value":"é"})),
        RequestBody::Form(vec![("value".into(), "a+b".into())]),
        RequestBody::Text("text".into()),
        RequestBody::Bytes(b"bytes".to_vec()),
    ] {
        let (url, blocking_task) = fixture("response");
        let mut spec = RequestSpec::new(::http::Method::POST, url);
        spec.body = Some(body.clone());
        spec.query = vec![("key".into(), "a+b".into())];
        spec.headers = header_map([("x-test", "value")]).unwrap();
        let blocking = reqwest::blocking::Client::new();
        let request = build_blocking(&blocking, spec).unwrap();
        assert_eq!(
            read_blocking_limited(send_blocking(&blocking, request).unwrap(), 8).unwrap(),
            b"response"
        );
        let blocking_wire = blocking_task.join().unwrap();
        let (url, async_task) = fixture("response");
        let mut spec = RequestSpec::new(::http::Method::POST, url);
        spec.body = Some(body);
        spec.query = vec![("key".into(), "a+b".into())];
        spec.headers = header_map([("x-test", "value")]).unwrap();
        runtime.block_on(async {
            let client = reqwest::Client::new();
            let request = build_async(&client, spec).unwrap();
            assert_eq!(
                read_async_limited(send_async(&client, request).await.unwrap(), 8)
                    .await
                    .unwrap(),
                b"response"
            );
        });
        let async_wire = async_task.join().unwrap();
        assert!(blocking_wire.starts_with("POST /echo?key=a%2Bb HTTP/1.1"));
        assert!(async_wire.starts_with("POST /echo?key=a%2Bb HTTP/1.1"));
        assert!(async_wire.contains("x-test: value"));
        assert_eq!(
            blocking_wire.split("\r\n\r\n").nth(1),
            async_wire.split("\r\n\r\n").nth(1)
        );
    }
}
#[test]
fn readers_reject_oversized_responses_and_preserve_error_identity() {
    let (url, task) = fixture("oversized");
    let client = reqwest::blocking::Client::new();
    let request = build_blocking(&client, RequestSpec::get(url)).unwrap();
    let error = read_blocking_limited(send_blocking(&client, request).unwrap(), 3).unwrap_err();
    assert!(matches!(error, HttpError::ResponseTooLarge(3)));
    task.join().unwrap();
    assert_eq!(
        crate::errors::extract_error_code(&error).as_deref(),
        Some("RUNI608")
    );
    let (url, task) = fixture("oversized");
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let client = reqwest::Client::new();
        let request = build_async(&client, RequestSpec::get(url)).unwrap();
        assert!(matches!(
            read_async_limited(send_async(&client, request).await.unwrap(), 3).await,
            Err(HttpError::ResponseTooLarge(3))
        ));
    });
    task.join().unwrap();
}

fn delayed_fixture() -> (Url, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let task = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut bytes = [0; 1024];
        let _ = stream.read(&mut bytes);
        thread::sleep(Duration::from_millis(250));
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
    });
    (url, task)
}
#[test]
fn per_request_timeouts_apply_to_both_execution_modes() {
    let (url, task) = delayed_fixture();
    let mut spec = RequestSpec::get(url);
    spec.timeout = Some(Duration::from_millis(50));
    let client = reqwest::blocking::Client::new();
    let request = build_blocking(&client, spec).unwrap();
    assert!(send_blocking(&client, request).unwrap_err().is_timeout());
    task.join().unwrap();
    let (url, task) = delayed_fixture();
    let mut spec = RequestSpec::get(url);
    spec.timeout = Some(Duration::from_millis(50));
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let client = reqwest::Client::new();
        let request = build_async(&client, spec).unwrap();
        assert!(send_async(&client, request).await.unwrap_err().is_timeout());
    });
    task.join().unwrap();
}
fn redirect_fixture(follow: bool) -> (Url, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!(
        "http://{}/initial",
        listener.local_addr().unwrap()
    ))
    .unwrap();
    let task = thread::spawn(move || {
        for redirected in 0..if follow { 2 } else { 1 } {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = [0; 1024];
            let _ = stream.read(&mut bytes);
            let response = if redirected == 0 {
                "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            } else {
                "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            };
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
    (url, task)
}
#[test]
fn supplied_client_redirect_policy_is_preserved() {
    for follow in [false, true] {
        let (url, task) = redirect_fixture(follow);
        let policy = if follow {
            reqwest::redirect::Policy::limited(3)
        } else {
            reqwest::redirect::Policy::none()
        };
        let client = reqwest::blocking::Client::builder()
            .redirect(policy)
            .build()
            .unwrap();
        let response = send_blocking(
            &client,
            build_blocking(&client, RequestSpec::get(url)).unwrap(),
        )
        .unwrap();
        assert_eq!(response.status().as_u16(), if follow { 200 } else { 302 });
        task.join().unwrap();
        let (url, task) = redirect_fixture(follow);
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let policy = if follow {
                reqwest::redirect::Policy::limited(3)
            } else {
                reqwest::redirect::Policy::none()
            };
            let client = reqwest::Client::builder().redirect(policy).build().unwrap();
            let response = send_async(
                &client,
                build_async(&client, RequestSpec::get(url)).unwrap(),
            )
            .await
            .unwrap();
            assert_eq!(response.status().as_u16(), if follow { 200 } else { 302 });
        });
        task.join().unwrap();
    }
}
#[test]
fn native_streaming_builders_are_owned_without_a_clone_requirement() {
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(vec![1u8, 2, 3])]);
    let client = reqwest::Client::new();
    let builder = client
        .post("http://localhost/")
        .body(reqwest::Body::wrap_stream(stream));
    assert!(builder.try_clone().is_none());
    let request = builder.build().unwrap();
    assert!(request.try_clone().is_none());
    let multipart = client
        .post("http://localhost/")
        .multipart(reqwest::multipart::Form::new().text("field", "value"));
    assert!(multipart.try_clone().is_none());
    assert!(multipart.build().is_ok());
}
#[test]
fn decoding_uses_the_same_json_bytes_and_limits() {
    let (url, task) = fixture("{\"value\":7}");
    let client = reqwest::blocking::Client::new();
    let response = send_blocking_builder(client.get(url)).unwrap();
    assert_eq!(
        read_blocking_json::<serde_json::Value>(response, 32).unwrap(),
        serde_json::json!({"value":7})
    );
    task.join().unwrap();
    let (url, task) = fixture("invalid");
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let response = send_async_builder(reqwest::Client::new().get(url))
            .await
            .unwrap();
        assert!(matches!(
            read_async_json::<serde_json::Value>(response, 32).await,
            Err(HttpError::Body(_))
        ));
    });
    task.join().unwrap();
}
