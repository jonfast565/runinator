use super::*;
use crate::git_hub_transport::request_url;
use reqwest::Url;
use std::time::Duration;

fn server(request_count: usize) -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..request_count {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = [0; 4096];
            let count = stream.read(&mut bytes).unwrap();
            sender
                .send(String::from_utf8_lossy(&bytes[..count]).into_owned())
                .unwrap();
            let body = r#"{"id":7}"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    (format!("http://{address}/"), receiver)
}

#[test]
fn operations_own_github_endpoint_construction() {
    let spec = GitHubOperation::CheckRuns {
        repository: "octo/example".into(),
        git_ref: "abc".into(),
        per_page: Some(100),
        page: Some(2),
    }
    .request();
    let url = request_url(&Url::parse(API_ROOT).unwrap(), &spec).unwrap();
    assert_eq!(url.path(), "/repos/octo/example/commits/abc/check-runs");
    assert_eq!(url.query(), Some("per_page=100&page=2"));
}

#[test]
fn consumers_do_not_construct_github_calls_directly() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    for relative in [
        "runinator-provider-github/src/lib.rs",
        "runinator-adapter-host/src/main.rs",
    ] {
        let source = std::fs::read_to_string(root.join(relative)).unwrap();
        assert!(
            !source.contains("api.github.com"),
            "{relative} constructs a GitHub URL"
        );
        assert!(
            !source.contains("reqwest::"),
            "{relative} calls GitHub through reqwest"
        );
        assert!(
            !source.contains("Command::new(\"gh\")"),
            "{relative} spawns gh directly"
        );
    }
}

#[tokio::test]
async fn blocking_and_async_clients_share_operation_behavior() {
    let (root, requests) = server(2);
    let asynchronous = AsyncGitHubClient::http_at(&root, "secret", Duration::from_secs(2)).unwrap();
    let async_value = asynchronous
        .execute(GitHubOperation::Repository {
            repository: "octo/example".into(),
        })
        .await
        .unwrap();
    let blocking_root = root.clone();
    let blocking_value = tokio::task::spawn_blocking(move || {
        GitHubClient::http_at(&blocking_root, "secret", Duration::from_secs(2))
            .unwrap()
            .execute(GitHubOperation::Repository {
                repository: "octo/example".into(),
            })
            .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(async_value, blocking_value);
    for request in [requests.recv().unwrap(), requests.recv().unwrap()] {
        assert!(
            request.starts_with("GET /repos/octo/example HTTP/1.1"),
            "unexpected request: {request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer secret")
        );
    }
}
