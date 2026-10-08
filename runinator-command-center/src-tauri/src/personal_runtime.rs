use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use tauri::{AppHandle, Manager};

const OVERRIDE_KEYS: &[&str] = &[
    "RUNINATOR_COMMAND_CENTER_SERVICE_URL",
    "RUNINATOR_SERVICE_URL",
    "RUNINATOR_WS_SERVICE_URL",
    "WS_API_BASE_URL",
    "RUNINATOR_WS_SERVICE_HOST",
];

pub async fn ensure_local(app: &AppHandle) -> Result<String, String> {
    if OVERRIDE_KEYS
        .iter()
        .any(|key| std::env::var_os(key).is_some())
    {
        return Ok("Using configured service".into());
    }
    if std::env::var("RUNINATOR_OPERATING_PROFILE").is_ok_and(|profile| profile != "personal") {
        return Ok("Using selected operating profile".into());
    }
    let resources = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?;
    if !resources.join("runtime").is_dir() && std::env::var_os("TAURI_DEV").is_none() {
        return Ok("Runtime is managed separately".into());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|error| error.to_string())?;
    let port = std::env::var("RUNINATOR_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(8080);
    let service_url = format!("http://127.0.0.1:{port}/system/profile");
    if service_ready(&client, &service_url).await {
        return Ok("Connected to local runtime".into());
    }
    let binary = locate_binary(app, "runinator-standalone")?;
    let output = tokio::task::spawn_blocking(move || {
        Command::new(&binary)
            .env("PATH", crate::personal_environment::local_path())
            .args(["start", "--profile", "personal", "--no-default-pack"])
            .output()
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Local runtime could not start: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    for _ in 0..60 {
        if service_ready(&client, &service_url).await {
            return Ok("Local runtime ready".into());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Err("Local runtime did not become ready. Open the standalone log for details.".into())
}

async fn service_ready(client: &reqwest::Client, url: &str) -> bool {
    let Ok(response) = runinator_platform::http::send_async_builder(client.get(url)).await else {
        return false;
    };
    if !response.status().is_success() {
        return false;
    }
    response
        .json::<serde_json::Value>()
        .await
        .is_ok_and(|value| value.get("profile").is_some())
}

fn locate_binary(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let filename = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.into()
    };
    let resources = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?;
    let bundled = resources.join("runtime").join(&filename);
    if bundled.is_file() {
        return Ok(bundled);
    }
    let development = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug")
        .join(&filename);
    if development.is_file() {
        return Ok(development);
    }
    Err(format!(
        "Bundled {name} was not found. Reinstall the Personal edition."
    ))
}

#[tauri::command]
pub async fn retry_personal_runtime(app: AppHandle) -> Result<String, String> {
    ensure_local(&app).await
}
