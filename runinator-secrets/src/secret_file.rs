//! atomic persistence for issued credentials.

use std::io;
use std::path::Path;

/// write a credential through a sibling temporary file, fsync it, apply owner-only permissions on
/// unix, then atomically rename it into place. a crash leaves either the old complete credential or
/// the new complete credential, never a truncated key.
pub fn write_secret_file_atomic(path: &Path, secret: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "secret path has no parent"))?;
    std::fs::create_dir_all(parent)?;
    runinator_platform::filesystem::atomic_replace_with_mode(path, secret, Some(0o600)).map_err(
        |error| match error {
            runinator_platform::filesystem::FileError::Io(error) => error,
            error => io::Error::other(error),
        },
    )
}

// keep the fallible write sequence separate so every failure reaches temporary-file cleanup.

#[cfg(test)]
#[path = "secret_file_tests.rs"]
mod tests;
