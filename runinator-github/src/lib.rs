//! Shared typed GitHub API clients.

pub mod errors;

mod async_git_hub_client;
mod git_hub_client;
mod request_spec;

use std::{process::Stdio, time::Duration};

use reqwest::{Method, Url};
use serde_json::{Value, json};
use tokio::{process::Command, time::timeout};

pub use async_git_hub_client::AsyncGitHubClient;
pub use git_hub_client::GitHubClient;

use errors::GitHubError;
use request_spec::RequestSpec;

const API_ROOT: &str = "https://api.github.com";
const ACCEPT: &str = "application/vnd.github+json";

mod git_hub_transport;
use self::git_hub_transport::GitHubTransport;

mod git_hub_operation;
pub use self::git_hub_operation::GitHubOperation;

fn request(method: Method, path: String, body: Option<Value>) -> RequestSpec {
    RequestSpec {
        method,
        path,
        query: Vec::new(),
        body,
    }
}

fn get(path: String) -> RequestSpec {
    request(Method::GET, path, None)
}
fn post(path: String, body: Value) -> RequestSpec {
    request(Method::POST, path, Some(body))
}

fn request_url(api_root: &Url, spec: &RequestSpec) -> Result<Url, GitHubError> {
    let mut url = api_root
        .join(spec.path.trim_start_matches('/'))
        .map_err(GitHubError::config)?;
    if !spec.query.is_empty() {
        url.query_pairs_mut().extend_pairs(spec.query.iter());
    }
    Ok(url)
}

async fn execute_http(
    client: &reqwest::Client,
    token: &str,
    api_root: &Url,
    spec: RequestSpec,
) -> Result<Value, GitHubError> {
    let url = request_url(api_root, &spec)?;
    let mut request = client
        .request(spec.method, url)
        .bearer_auth(token)
        .header("Accept", ACCEPT)
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(body) = spec.body {
        request = request.json(&body);
    }
    let response = request.send().await.map_err(GitHubError::request)?;
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok());
    let status = response.status();
    let text = response.text().await.map_err(GitHubError::request)?;
    if !status.is_success() {
        return Err(GitHubError::status(status.as_u16(), text, retry_after));
    }
    decode(status.as_u16(), &text)
}

async fn execute_cli(
    token: Option<&str>,
    duration: Duration,
    max_output_bytes: usize,
    spec: RequestSpec,
) -> Result<Value, GitHubError> {
    let url = request_url(&Url::parse(API_ROOT).map_err(GitHubError::config)?, &spec)?;
    let endpoint = url.as_str().strip_prefix(API_ROOT).unwrap_or(url.as_str());
    let mut command = Command::new("gh");
    command
        .args([
            "api",
            "--method",
            spec.method.as_str(),
            "--header",
            &format!("Accept: {ACCEPT}"),
            "--header",
            "X-GitHub-Api-Version: 2022-11-28",
            endpoint,
        ])
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_PAGER", "cat")
        .env("NO_COLOR", "1")
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(token) = token {
        command.env("GH_TOKEN", token);
    }
    if let Some(body) = spec.body {
        command.args(["--input", "-"]);
        command.stdin(Stdio::piped());
        let mut child = command.spawn().map_err(GitHubError::command)?;
        if let Some(mut stdin) = child.stdin.take() {
            use tokio::io::AsyncWriteExt;
            stdin
                .write_all(&serde_json::to_vec(&body).map_err(GitHubError::json)?)
                .await
                .map_err(GitHubError::command)?;
        }
        let output = timeout(duration, child.wait_with_output())
            .await
            .map_err(|_| GitHubError::timeout())?
            .map_err(GitHubError::command)?;
        return decode_cli_output(output, max_output_bytes);
    }
    let output = timeout(duration, command.output())
        .await
        .map_err(|_| GitHubError::timeout())?
        .map_err(GitHubError::command)?;
    decode_cli_output(output, max_output_bytes)
}

fn decode_cli_output(
    output: std::process::Output,
    max_output_bytes: usize,
) -> Result<Value, GitHubError> {
    if output.stdout.len().saturating_add(output.stderr.len()) > max_output_bytes {
        return Err(GitHubError::output_too_large(max_output_bytes));
    }
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if message.to_ascii_lowercase().contains("rate limit") {
            GitHubError::status(429, message, None)
        } else {
            GitHubError::command(message)
        });
    }
    decode(200, &String::from_utf8_lossy(&output.stdout))
}

fn decode(status: u16, text: &str) -> Result<Value, GitHubError> {
    if text.trim().is_empty() {
        return Ok(json!({ "status": status }));
    }
    serde_json::from_str(text).map_err(GitHubError::json)
}

#[cfg(test)]
mod tests {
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
        let asynchronous =
            AsyncGitHubClient::http_at(&root, "secret", Duration::from_secs(2)).unwrap();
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
}
