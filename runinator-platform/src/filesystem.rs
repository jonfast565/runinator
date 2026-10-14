//! Native file operations with bounded reads and durable atomic replacement.
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;
mod confined_root;
pub use confined_root::ConfinedRoot;
mod path_boundary_error;
pub use path_boundary_error::PathBoundaryError;
mod file_error;
pub use file_error::FileError;

pub fn sync_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
pub fn atomic_replace_with_mode(
    path: &Path,
    bytes: &[u8],
    mode: Option<u32>,
) -> Result<(), FileError> {
    let parent = path
        .parent()
        .map(|parent| {
            if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            }
        })
        .ok_or(FileError::ParentMissing)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    #[cfg(unix)]
    if let Some(mode) = mode {
        use std::os::unix::fs::PermissionsExt;
        temporary
            .as_file()
            .set_permissions(fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| FileError::Io(error.error))?;
    sync_dir(parent)?;
    Ok(())
}
pub fn atomic_replace(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    atomic_replace_with_mode(path, bytes, None)
}
pub fn read_limited(reader: &mut (impl Read + ?Sized), max: usize) -> Result<Vec<u8>, FileError> {
    let mut bytes = Vec::new();
    reader
        .take((max as u64).saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(FileError::ReadLimitDuring);
    }
    Ok(bytes)
}
pub fn read_file_limited(path: &Path, max: usize) -> Result<Vec<u8>, FileError> {
    let mut file = File::open(path)?;
    if file.metadata()?.len() > max as u64 {
        return Err(FileError::ReadLimitBefore);
    }
    read_limited(&mut file, max)
}
pub fn read_at(file: &File, mut buffer: &mut [u8], mut offset: u64) -> Result<(), FileError> {
    while !buffer.is_empty() {
        #[cfg(unix)]
        let result = std::os::unix::fs::FileExt::read_at(file, buffer, offset);
        #[cfg(windows)]
        let result = std::os::windows::fs::FileExt::seek_read(file, buffer, offset);
        #[cfg(not(any(unix, windows)))]
        let result: io::Result<usize> = Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "positional I/O unavailable",
        ));
        let count = match result {
            Ok(0) => return Err(FileError::Truncated),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(FileError::Io(error)),
        };
        offset = offset
            .checked_add(count as u64)
            .ok_or(FileError::OffsetOverflow)?;
        buffer = &mut buffer[count..];
    }
    Ok(())
}
/// Copies regular files and directories; symlinks are skipped, matching the build tooling contract.
pub fn copy_dir_recursive(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in walkdir::WalkDir::new(source) {
        let entry = entry.map_err(io::Error::other)?;
        let relative = entry
            .path()
            .strip_prefix(source)
            .map_err(io::Error::other)?;
        let target = destination.join(relative);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), target).map_err(|error| {
                io::Error::other(format!(
                    "failed to copy {}: {error}",
                    entry.path().display()
                ))
            })?;
        }
    }
    Ok(())
}
#[cfg(test)]
#[path = "filesystem_tests.rs"]
mod tests;

mod process_working_directory;
pub use process_working_directory::resolve_working_dir;
