use crate::{API_ROOT, errors::GitHubError, request_spec::RequestSpec};
use reqwest::Url;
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

pub(super) fn request_url(api_root: &Url, spec: &RequestSpec) -> Result<Url, GitHubError> {
    let mut url = api_root
        .join(spec.path.trim_start_matches('/'))
        .map_err(GitHubError::config)?;
    if !spec.query.is_empty() {
        url.query_pairs_mut().extend_pairs(spec.query.iter());
    }
    Ok(url)
}

pub(super) async fn execute_http(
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

pub(super) async fn execute_cli(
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
