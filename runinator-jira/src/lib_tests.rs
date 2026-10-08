use std::time::Duration;

use super::*;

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
            let body = r#"{"id":"10"}"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    (format!("http://{address}"), receiver)
}

#[test]
fn operations_own_jira_endpoint_construction() {
    let base = validate_base_url("https://acme.atlassian.net").unwrap();
    let spec = JiraOperation::Search {
        jql: "project = RUNI".into(),
        fields: "summary".into(),
        max_results: Some(100),
        next_page_token: Some("next".into()),
    }
    .request(&base)
    .unwrap();
    assert_eq!(spec.url.path(), "/rest/api/3/search/jql");
    assert_eq!(
        spec.query.last(),
        Some(&("nextPageToken".into(), "next".into()))
    );
}

#[test]
fn consumers_do_not_construct_jira_calls_directly() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    for relative in [
        "runinator-provider-jira/src/provider.rs",
        "runinator-provider-jira/src/search.rs",
        "runinator-provider-jira/src/comments.rs",
        "runinator-adapter-host/src/main.rs",
    ] {
        let source = std::fs::read_to_string(root.join(relative)).unwrap();
        assert!(
            !source.contains("/rest/api/3"),
            "{relative} constructs a Jira URL"
        );
        assert!(
            !source.contains("reqwest::"),
            "{relative} calls Jira through reqwest"
        );
    }
}

#[tokio::test]
async fn blocking_and_async_clients_share_operation_behavior() {
    let (root, requests) = server(2);
    let credentials = JiraCredentials {
        email: "dev@example.com".into(),
        token: "secret".into(),
    };
    let asynchronous =
        AsyncJiraClient::new(&root, credentials.clone(), Duration::from_secs(2)).unwrap();
    let async_value = asynchronous
        .execute(JiraOperation::Issue {
            key: "RUNI-1".into(),
            fields: None,
        })
        .await
        .unwrap();
    let blocking_root = root.clone();
    let blocking_value = tokio::task::spawn_blocking(move || {
        JiraClient::new(&blocking_root, credentials, Duration::from_secs(2))
            .unwrap()
            .execute(JiraOperation::Issue {
                key: "RUNI-1".into(),
                fields: None,
            })
            .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(async_value, blocking_value);
    for request in [requests.recv().unwrap(), requests.recv().unwrap()] {
        assert!(request.starts_with("GET /rest/api/3/issue/RUNI-1 HTTP/1.1"));
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: basic ")
        );
    }
}
