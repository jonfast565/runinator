use runinator_models::workspaces::WorkspaceLimits;
use runinator_platform::errors::SendableError;
use runinator_workspace::{
    native, revision,
    storage::{
        staging::{EmptyStore, Staging},
        view::View,
    },
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::Path,
};

/// bounded native workspace transfers preserve links, sparse files, modes, and deletions.
pub fn export_directory(
    root: &Path,
    output: impl Write,
    limits: WorkspaceLimits,
) -> Result<(), SendableError> {
    let scratch = tempfile::tempdir()?;
    let (edit, _) = revision::capture(
        Staging::new(EmptyStore, scratch.path())?,
        root,
        &BTreeMap::new(),
        limits,
        scratch.path(),
    )?;
    let id = edit.finish("invocation transfer", None)?;
    native::export(&edit.store, id, scratch.path(), output)
}

pub fn import_directory(
    input: impl Read,
    root: &Path,
    limits: WorkspaceLimits,
) -> Result<(), SendableError> {
    let scratch = tempfile::tempdir()?;
    let (store, id, _) = native::import_packed(input, scratch.path(), limits)?;
    std::fs::create_dir_all(root)?;
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(entry.path())?;
        } else {
            std::fs::remove_file(entry.path())?;
        }
    }
    revision::materialize(&View::new(&store, id)?, root)
}

#[cfg(test)]
#[path = "runner_transfer_tests.rs"]
mod tests;
