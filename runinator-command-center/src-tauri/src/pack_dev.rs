use std::{
    fs,
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use runinator_models::{
    bundles::SettingsBundle,
    settings::SettingSummary,
    workflows::{WorkflowBundle, WorkflowDefinition, WorkflowTrigger},
};
use runinator_rexrap::WorkflowSignature;
use serde::Serialize;

use crate::error::{CommandError, CommandResult};

#[tauri::command]
pub async fn inspect_dev_pack(
    path: String,
    skip_settings: Option<bool>,
) -> CommandResult<DevPackInspectResult> {
    tokio::task::spawn_blocking(move || inspect_pack(path, skip_settings))
        .await
        .map_err(|error| command_error(error.to_string()))?
}

fn inspect_pack(path: String, skip_settings: Option<bool>) -> CommandResult<DevPackInspectResult> {
    let source = resolve_pack_path(&path);
    let bundle = load_workflow_bundle(&source)?;
    let settings = if skip_settings.unwrap_or(false) {
        None
    } else {
        load_pack_settings(&source)?
    };
    let setting_summaries = settings
        .as_ref()
        .map(|bundle| {
            bundle
                .settings
                .iter()
                .map(|entry| SettingSummary {
                    // Authored pack settings have no server identity until import. Completion only
                    // needs their paths, so use the nil UUID as an explicit provisional sentinel.
                    id: uuid::Uuid::nil(),
                    org_id: None,
                    scope: entry.scope.clone(),
                    name: entry.name.clone(),
                    kind: entry.kind,
                    expires_at: entry.expires_at,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(DevPackInspectResult {
        path: source.display().to_string(),
        files: pack_source_files(&source)?,
        workflows: bundle.workflows,
        triggers: bundle.triggers,
        settings_count: setting_summaries.len(),
        settings: setting_summaries,
    })
}

#[tauri::command]
pub async fn read_dev_pack_file(path: String) -> CommandResult<DevPackTextFile> {
    tokio::task::spawn_blocking(move || read_pack_file(path))
        .await
        .map_err(|error| command_error(error.to_string()))?
}

fn read_pack_file(path: String) -> CommandResult<DevPackTextFile> {
    let source = resolve_pack_path(&path);
    Ok(DevPackTextFile {
        path: source.display().to_string(),
        content: fs::read_to_string(&source)
            .map_err(|err| CommandError::Unexpected(err.to_string()))?,
        modified_at: file_modified(&source),
    })
}

#[tauri::command]
pub async fn write_dev_pack_file(path: String, content: String) -> CommandResult<DevPackTextFile> {
    tokio::task::spawn_blocking(move || write_pack_file(path, content))
        .await
        .map_err(|error| command_error(error.to_string()))?
}

fn write_pack_file(path: String, content: String) -> CommandResult<DevPackTextFile> {
    let source = resolve_pack_path(&path);
    if source.extension().and_then(|ext| ext.to_str()) != Some("rrx") {
        return Err(command_error(
            "only .rrx source files can be saved from the dev panel",
        ));
    }
    fs::write(&source, content).map_err(|err| CommandError::Unexpected(err.to_string()))?;
    read_pack_file(source.display().to_string())
}

#[tauri::command]
pub async fn prepare_dev_pack(
    path: String,
    skip_settings: Option<bool>,
) -> CommandResult<DevPackPrepared> {
    tokio::task::spawn_blocking(move || {
        let source = resolve_pack_path(&path);
        let bundle = load_workflow_bundle(&source)?;
        let settings = if skip_settings.unwrap_or(false) {
            None
        } else {
            load_pack_settings(&source)?
        };
        let bytes = runinator_pack_wire::pack::build_pack_zip(&bundle, settings.as_ref(), None)
            .map_err(|error| command_error(error.to_string()))?;
        Ok(DevPackPrepared {
            path,
            files: pack_source_files(&source)?,
            bytes,
        })
    })
    .await
    .map_err(|error| command_error(error.to_string()))?
}

/// Pack paths are typed relative to the repository (`packs/hello-world`), but a development build
/// runs from `src-tauri`. Keep a path that resolves where the app runs; otherwise fall back to the
/// source checkout this build came from, when it still exists.
fn resolve_pack_path(path: &str) -> PathBuf {
    resolve_pack_path_from(path, &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn resolve_pack_path_from(path: &str, checkout: &Path) -> PathBuf {
    let source = PathBuf::from(path);

    if source.is_absolute() || source.exists() {
        return source;
    }

    let candidate = checkout.join(&source);

    if !candidate.exists() {
        return source;
    }

    candidate.canonicalize().unwrap_or(candidate)
}

fn command_error(message: impl Into<String>) -> CommandError {
    CommandError::Unexpected(message.into())
}

fn file_modified(path: &Path) -> Option<DateTime<Utc>> {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .map(DateTime::<Utc>::from)
}

fn pack_source_files(path: &Path) -> CommandResult<Vec<DevPackFile>> {
    let files = runinator_pack::source::pack_source_files(path)
        .map_err(|err| command_error(err.to_string()))?;
    Ok(source_file_summaries(files))
}

fn source_file_summaries(mut paths: Vec<PathBuf>) -> Vec<DevPackFile> {
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            let metadata = fs::metadata(&path).ok();
            DevPackFile {
                kind: source_file_kind(&path),
                path: path.display().to_string(),
                size_bytes: metadata.as_ref().map(|meta| meta.len()),
                modified_at: metadata
                    .as_ref()
                    .and_then(|meta| meta.modified().ok())
                    .map(DateTime::<Utc>::from),
            }
        })
        .collect()
}

fn source_file_kind(path: &Path) -> String {
    if path.is_dir() {
        return "directory".into();
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rrx") => "rrx source".into(),
        Some("json") => "json".into(),
        _ => "file".into(),
    }
}

fn load_pack_settings(path: &Path) -> CommandResult<Option<SettingsBundle>> {
    runinator_pack::source::load_pack_settings(path).map_err(|err| command_error(err.to_string()))
}

fn load_workflow_bundle(path: &Path) -> CommandResult<WorkflowBundle> {
    runinator_pack::source::load_workflow_bundle(path).map_err(|err| command_error(err.to_string()))
}

pub(crate) fn rexrap_context_workflow_signatures(
    path: &Path,
    current_source: Option<&str>,
) -> CommandResult<Vec<WorkflowSignature>> {
    runinator_pack::source::rexrap_context_workflow_signatures(path, current_source)
        .map_err(|err| command_error(err.to_string()))
}

mod dev_pack_file;
pub use dev_pack_file::DevPackFile;

mod dev_pack_inspect_result;
pub use dev_pack_inspect_result::DevPackInspectResult;

mod dev_pack_prepared;
pub use dev_pack_prepared::DevPackPrepared;

mod dev_pack_text_file;
pub use dev_pack_text_file::DevPackTextFile;

#[cfg(test)]
#[path = "pack_dev_tests.rs"]
mod tests;
