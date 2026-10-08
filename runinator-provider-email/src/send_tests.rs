//! SMTP message construction and notification delivery.

use super::*;

use std::{
    env,
    ffi::OsString,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Mutex, MutexGuard, OnceLock},
    thread,
    time::Duration,
};

use runinator_models::json;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::value::Value;
use uuid::Uuid;

#[test]
fn notification_action_posts_notification_record() {
    let notification_id = Uuid::now_v7();
    let (service_url, request_handle) =
        spawn_notification_server(format!(r#"{{"id":"{notification_id}"}}"#));
    let _env = ServiceUrlEnvGuard::set(&service_url);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let run_id = Uuid::now_v7();
    let request = ProviderExecutionRequest {
        run_id: Some(run_id),
        action_name: "email".into(),
        action_function: "notify".into(),
        parameters: json!({
            "title": "Build finished",
            "body": "Release build completed",
            "severity": "success",
            "target": "command-center",
            "metadata": { "workflow": "release" }
        }),
        timeout_secs: 30,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let result = runtime.block_on(send_notification(&request)).unwrap();
    assert_eq!(
        result.output_json.as_ref().unwrap()["notification_id"],
        json!(notification_id.to_string())
    );

    let recorded = request_handle.join().unwrap();
    assert_eq!(recorded.path, "/notifications");

    let body: Value = serde_json::from_str(&recorded.body).unwrap();
    assert_eq!(body["workflow_run_id"], json!(run_id.to_string()));
    assert_eq!(body["channel"], json!("in_app"));
    assert_eq!(body["severity"], json!("success"));
    assert_eq!(body["title"], json!("Build finished"));
    assert_eq!(body["body"], json!("Release build completed"));
    assert_eq!(body["target"], json!("command-center"));
    assert_eq!(body["metadata"]["workflow"], json!("release"));
}

fn spawn_notification_server(
    response_body: String,
) -> (String, thread::JoinHandle<RecordedRequest>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let recorded = read_http_request(&mut stream);
        let response = format!(
            "HTTP/1.1 201 Created\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        stream.write_all(response.as_bytes()).unwrap();
        recorded
    });
    (format!("http://{addr}"), handle)
}

fn read_http_request(stream: &mut TcpStream) -> RecordedRequest {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        let read = stream.read(&mut chunk).unwrap();
        assert_ne!(read, 0, "client closed before sending headers");
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(index) = find_header_end(&buffer) {
            break index;
        }
    };

    let headers = String::from_utf8_lossy(&buffer[..header_end]);
    let request_line = headers.lines().next().unwrap();
    let path = request_line.split_whitespace().nth(1).unwrap().to_string();
    let content_length = content_length(&headers);
    let body_start = header_end + 4;
    while buffer.len() < body_start + content_length {
        let read = stream.read(&mut chunk).unwrap();
        assert_ne!(read, 0, "client closed before sending body");
        buffer.extend_from_slice(&chunk[..read]);
    }

    RecordedRequest {
        path,
        body: String::from_utf8(buffer[body_start..body_start + content_length].to_vec()).unwrap(),
    }
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn content_length(headers: &str) -> usize {
    headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0)
}

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[path = "tests/recorded_request.rs"]
mod recorded_request;
use recorded_request::RecordedRequest;

#[path = "tests/service_url_env_guard.rs"]
mod service_url_env_guard;
use service_url_env_guard::ServiceUrlEnvGuard;

#[test]
fn email_body_selects_html_when_present() {
    for (html, content_type, body) in [
        (None, "text/plain", "plain body"),
        (
            Some("<p>html body</p>".to_owned()),
            "text/html",
            "<p>html body</p>",
        ),
        (Some(String::new()), "text/html", ""),
    ] {
        let message = build_email(
            "from@example.com".parse().unwrap(),
            "to@example.com".parse().unwrap(),
            "Subject",
            "plain body",
            html,
        )
        .unwrap();
        let formatted = String::from_utf8(message.formatted()).unwrap();
        assert!(formatted.contains(&format!("Content-Type: {content_type}")));
        assert!(formatted.contains("Subject: Subject\r\n"));
        assert_eq!(formatted.split_once("\r\n\r\n").unwrap().1, body);
    }
}
