use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::error::{CommandError, CommandResult};

#[tauri::command]
pub async fn choose_personal_source(app: AppHandle) -> CommandResult<Option<Value>> {
    let selected = tokio::task::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
        .await
        .map_err(|error| CommandError::Unexpected(error.to_string()))?;
    let Some(selected) = selected else {
        return Ok(None);
    };
    let path = selected
        .into_path()
        .map_err(|error| CommandError::Unexpected(error.to_string()))?;
    tokio::task::spawn_blocking(move || inspect_source(&path))
        .await
        .map_err(|error| CommandError::Unexpected(error.to_string()))?
        .map(Some)
}

fn inspect_source(path: &Path) -> CommandResult<Value> {
    let root = git(path, &["rev-parse", "--show-toplevel"])?;
    let root = root.trim();
    let revision = git(Path::new(root), &["rev-parse", "HEAD"])?;
    let changes = git(Path::new(root), &["status", "--porcelain"])?;
    Ok(json!({
        "repository": root,
        "revision": revision.trim(),
        "dirty": !changes.trim().is_empty(),
    }))
}

fn git(path: &Path, args: &[&str]) -> CommandResult<String> {
    let output = Command::new("git")
        .env("PATH", crate::personal_environment::local_path())
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .map_err(|error| CommandError::Unexpected(format!("Git is unavailable: {error}")))?;
    if !output.status.success() {
        return Err(CommandError::Unexpected(format!(
            "The selected folder is not a usable Git repository: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[tauri::command]
pub async fn personal_agent_readiness(agent: String) -> CommandResult<Value> {
    let (program, version_args, auth_program, auth_args): (&str, &[&str], &str, &[&str]) =
        match agent.as_str() {
            "codex" => ("codex", &["--version"], "codex", &["login", "status"]),
            "claude" => ("claude", &["--version"], "claude", &["auth", "status"]),
            "copilot" => ("copilot", &["--version"], "gh", &["auth", "status"]),
            _ => return Err(CommandError::Unexpected("Unknown agent".into())),
        };
    tokio::task::spawn_blocking(move || {
        let git_installed = Command::new("git")
            .env("PATH", crate::personal_environment::local_path())
            .arg("--version")
            .output()
            .is_ok_and(|result| result.status.success());
        let installed = Command::new(program)
            .env("PATH", crate::personal_environment::local_path())
            .args(version_args)
            .output()
            .is_ok_and(|result| result.status.success());
        if !installed {
            return json!({"installed": false, "git_installed": git_installed, "authentication": "unknown"});
        }
        let authentication = match Command::new(auth_program)
            .env("PATH", crate::personal_environment::local_path())
            .args(auth_args)
            .output()
        {
            Ok(result) if result.status.success() => "ready",
            Ok(_) => "unknown",
            Err(_) => "unknown",
        };
        json!({"installed": true, "git_installed": git_installed, "authentication": authentication})
    })
    .await
    .map_err(|error| CommandError::Unexpected(error.to_string()))
}

#[cfg(test)]
#[path = "personal_tests.rs"]
mod tests;
