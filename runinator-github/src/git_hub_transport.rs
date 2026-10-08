use crate::{API_ROOT, errors::GitHubError};
use reqwest::Url;
use runinator_platform::http::{self, RequestBody, RequestSpec};
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::{process::Command, time::timeout};

const ACCEPT: &str = "application/vnd.github+json";

#[derive(Clone)]
pub(super) enum GitHubTransport {
    Http {
        client: reqwest::Client,
        token: String,
        api_root: Url,
    },
    Cli {
        token: Option<String>,
        timeout: Duration,
        max_output_bytes: usize,
    },
}

pub(super) async fn execute_http(
    client: &reqwest::Client,
    token: &str,
    mut spec: RequestSpec,
) -> Result<Value, GitHubError> {
    spec.headers = http::header_map([
        ("authorization", format!("Bearer {token}").as_str()),
        ("accept", ACCEPT),
        ("X-GitHub-Api-Version", "2022-11-28"),
    ])
    .map_err(GitHubError::http)?;
    let request = http::build_async(client, spec).map_err(GitHubError::http)?;
    let response = http::send_async(client, request)
        .await
        .map_err(GitHubError::request)?;
    let retry_after = http::retry_after_seconds(response.headers());
    let status = response.status();
    let text = response.text().await.map_err(GitHubError::request)?;
    if !status.is_success() {
        return Err(GitHubError::status(status.as_u16(), text, retry_after));
    }
    decode(status.as_u16(), &text)
}

pub(super) async fn execute_cli(
    token: Option<&str>,
    duration: Duration,
    max_output_bytes: usize,
    spec: RequestSpec,
) -> Result<Value, GitHubError> {
    let url = spec.resolved_url();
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
    if let Some(RequestBody::Json(body)) = spec.body {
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
        let output = command_output(duration, child.wait_with_output()).await?;
        return decode_cli_output(output, max_output_bytes);
    }
    let output = command_output(duration, command.output()).await?;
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

async fn command_output(
    duration: Duration,
    output: impl std::future::Future<Output = std::io::Result<std::process::Output>>,
) -> Result<std::process::Output, GitHubError> {
    timeout(duration, output)
        .await
        .map_err(|_| GitHubError::timeout())?
        .map_err(GitHubError::command)
}

#[cfg(all(test, unix))]
#[path = "git_hub_transport_tests.rs"]
mod tests;
