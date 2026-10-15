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
    if std::fs::symlink_metadata(root).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(crate::errors::INVALID_REQUEST.error("transfer root cannot be a symlink"));
    }
    std::fs::create_dir_all(root)?;
    // stage on the destination filesystem; a failed materialization must leave the old tree intact.
    let transaction = tempfile::Builder::new()
        .prefix(".runinator-transfer-")
        .tempdir_in(root)?;
    let staged = transaction.path().join("new");
    let backup = transaction.path().join("old");
    std::fs::create_dir(&staged)?;
    std::fs::create_dir(&backup)?;
    revision::materialize(&View::new(&store, id)?, &staged)?;
    let metadata = std::fs::metadata(&staged)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o700))?;
    }
    let mut saved = Vec::new();
    let mut installed = Vec::new();
    let result = (|| -> Result<(), SendableError> {
        for entry in std::fs::read_dir(root)? {
            let entry = entry?;
            if entry.path() == transaction.path() {
                continue;
            }
            std::fs::rename(entry.path(), backup.join(entry.file_name()))?;
            saved.push(entry.file_name());
        }
        for entry in std::fs::read_dir(&staged)? {
            let entry = entry?;
            std::fs::rename(entry.path(), root.join(entry.file_name()))?;
            installed.push(entry.file_name());
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut restored = true;
        for name in installed.iter().rev() {
            restored &= std::fs::rename(root.join(name), staged.join(name)).is_ok();
        }
        for name in saved.iter().rev() {
            restored &= std::fs::rename(backup.join(name), root.join(name)).is_ok();
        }
        if !restored {
            let recovery = transaction.keep();
            return Err(crate::errors::PACKAGE_UNREADABLE.error(format!(
                "workspace replacement failed; recovery files retained in {}: {error}",
                recovery.display()
            )));
        }
        return Err(error);
    }
    transaction.close()?;
    std::fs::set_permissions(root, metadata.permissions())?;
    std::fs::File::open(root)?
        .set_times(std::fs::FileTimes::new().set_modified(metadata.modified()?))?;
    Ok(())
}

#[cfg(test)]
#[path = "runner_transfer_tests.rs"]
mod tests;
