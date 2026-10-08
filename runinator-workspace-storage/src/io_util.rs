use crate::{
    Id,
    error::{Result, corrupt},
};
use std::{
    fs::{self, File},
    path::Path,
};
use tempfile::NamedTempFile;
pub fn hash_file(path: &Path) -> Result<Id> {
    Ok(Id(runinator_hash::sha256_reader(&mut File::open(path)?)?))
}
pub fn verify_file(path: &Path, expected: Id) -> Result<()> {
    if hash_file(path)? != expected {
        return Err(corrupt(format!("SHA-256 mismatch: {}", path.display())));
    }
    Ok(())
}
pub fn sync_dir(path: &Path) -> Result<()> {
    Ok(runinator_platform::filesystem::sync_dir(path)?)
}
pub fn atomic_replace(path: &Path, bytes: &[u8]) -> Result<()> {
    runinator_platform::filesystem::atomic_replace(path, bytes).map_err(map_file_error)
}
/// Install a complete, synced immutable blob. Existing blobs must verify.
pub fn install(tmp: NamedTempFile, dir: &Path, suffix: &str) -> Result<Id> {
    tmp.as_file().sync_all()?;
    let digest = hash_file(tmp.path())?;
    install_known(tmp, dir, suffix, digest)
}

/// Install a blob whose digest was computed while it was written.
pub fn install_known(tmp: NamedTempFile, dir: &Path, suffix: &str, digest: Id) -> Result<Id> {
    tmp.as_file().sync_all()?;
    let path = dir.join(format!("{digest}{suffix}"));
    if path.exists() {
        verify_file(&path, digest)?;
        return Ok(digest);
    }
    match tmp.persist_noclobber(&path) {
        Ok(_) => {}
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
            verify_file(&path, digest)?
        }
        Err(e) => return Err(e.error.into()),
    }
    sync_dir(dir)?;
    Ok(digest)
}
pub fn read_limited(path: &Path, max: usize) -> Result<Vec<u8>> {
    runinator_platform::filesystem::read_file_limited(path, max).map_err(map_file_error)
}
pub fn read_at(file: &File, buffer: &mut [u8], offset: u64) -> Result<()> {
    runinator_platform::filesystem::read_at(file, buffer, offset).map_err(map_file_error)
}
pub fn make_dirs(root: &Path) -> Result<()> {
    for name in ["packs", "indexes", "catalogs", "tmp"] {
        fs::create_dir_all(root.join(name))?;
    }
    sync_dir(root)
}

fn map_file_error(error: runinator_platform::filesystem::FileError) -> crate::error::Error {
    use runinator_platform::filesystem::FileError;
    match error {
        FileError::Io(error) => error.into(),
        FileError::ParentMissing => corrupt("path has no parent"),
        FileError::ReadLimitBefore => corrupt("file exceeds metadata limit"),
        FileError::ReadLimitDuring => corrupt("growing/oversized metadata file"),
        FileError::Truncated => corrupt("truncated on-disk record"),
        FileError::OffsetOverflow => corrupt("disk offset overflow"),
    }
}
