use runinator_platform::filesystem::{ConfinedRoot, PathBoundaryError};
use std::path::{Path, PathBuf};

use runinator_platform::env;
use runinator_platform::errors::SendableError;

use crate::errors::{IO, NOT_FOUND, PATH_OUTSIDE_ROOT, ROOT_NOT_CONFIGURED};

/// env var naming the directory this worker is confined to. set by the desktop host, never by the
/// server, so a workflow can never widen the sandbox.
pub(crate) const ROOT_ENV: &str = "RUNINATOR_LOCAL_FILES_ROOT";
/// env var that, when truthy, permits the mutating actions (`write_file`, `delete`).
pub(crate) const ALLOW_WRITE_ENV: &str = "RUNINATOR_LOCAL_FILES_ALLOW_WRITE";

/// locality marker stamped on every result and artifact this provider produces. it distinguishes
/// files that live on the user's machine (reachable only while this desktop worker is connected)
/// from cloud-stored artifacts the web service can stream directly.
pub(crate) const LOCATION_LOCAL: &str = "local";

/// the canonical, existing sandbox root. errors if unset or missing so the provider fails closed.
pub(crate) fn root() -> Result<PathBuf, SendableError> {
    let raw = env::non_empty(ROOT_ENV).ok_or_else(|| ROOT_NOT_CONFIGURED.error(ROOT_ENV))?;
    std::fs::canonicalize(&raw).map_err(|err| ROOT_NOT_CONFIGURED.error(format!("{raw}: {err}")))
}

/// whether the mutating actions are permitted on this worker.
pub(crate) fn writes_allowed() -> bool {
    env::flag(ALLOW_WRITE_ENV)
}

fn map_path_error(error: PathBoundaryError, relative: &str) -> SendableError {
    match error {
        PathBoundaryError::OutsideRoot => PATH_OUTSIDE_ROOT.error(relative),
        PathBoundaryError::Io(error) if error.kind() == std::io::ErrorKind::NotFound => {
            NOT_FOUND.error(relative)
        }
        PathBoundaryError::Io(error) => IO.error(format!("{relative}: {error}")),
    }
}

pub(crate) fn resolve_existing(root: &Path, relative: &str) -> Result<PathBuf, SendableError> {
    ConfinedRoot::new(root)
        .and_then(|root| root.resolve_existing(relative))
        .map_err(|error| map_path_error(error, relative))
}

pub(crate) fn resolve_optional(
    root: &Path,
    relative: &str,
) -> Result<Option<PathBuf>, SendableError> {
    ConfinedRoot::new(root)
        .and_then(|root| root.resolve_optional(relative))
        .map_err(|error| map_path_error(error, relative))
}

pub(crate) fn resolve_for_write(root: &Path, relative: &str) -> Result<PathBuf, SendableError> {
    ConfinedRoot::new(root)
        .and_then(|root| root.resolve_for_write(relative))
        .map_err(|error| map_path_error(error, relative))
}
