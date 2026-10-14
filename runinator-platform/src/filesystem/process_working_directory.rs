use crate::errors::SendableError;
use std::path::{Path, PathBuf};

/// Resolve a subprocess working directory while enforcing the worker-provided workspace fence.
/// Relative explicit paths are resolved below the workspace; absolute paths must already be below
/// it. Without an affinity, providers retain their historical explicit-directory behavior.
pub fn resolve_working_dir(
    workspace_path: Option<&str>,
    explicit: Option<&str>,
) -> Result<Option<PathBuf>, SendableError> {
    let explicit = explicit.filter(|value| !value.trim().is_empty());
    let Some(workspace) = workspace_path else {
        return Ok(explicit.map(|value| PathBuf::from(value.trim())));
    };
    let root = std::fs::canonicalize(workspace)?;
    let candidate = match explicit {
        Some(value) if Path::new(value.trim()).is_absolute() => PathBuf::from(value.trim()),
        Some(value) => root.join(value.trim()),
        None => root.clone(),
    };
    let candidate = std::fs::canonicalize(candidate)?;
    if !candidate.starts_with(&root) {
        return Err(Box::new(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "working directory escapes the assigned workspace",
        )));
    }
    Ok(Some(candidate))
}
