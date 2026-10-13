use crate::errors::INVALID_CODE;
use fs2::FileExt;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// A bounded, immutable source lease for an inline REXRAP code block.
pub(super) struct InlinePackage {
    pub directory: PathBuf,
    lease: File,
    cache: File,
}
impl InlinePackage {
    pub fn stage(
        language: &dyn runinator_package_runtime::foreign_languages::ForeignLanguageAdapter,
        source: &str,
        timeout: i64,
        token: &CancellationToken,
    ) -> Result<Self, SendableError> {
        if source.len() > 16 * 1024 * 1024 {
            return Err(INVALID_CODE.error("inline source exceeds its byte budget"));
        }
        let base = runinator_platform::env::non_empty("RUNINATOR_PACKAGE")
            .and_then(|package| {
                Path::new(&package)
                    .parent()
                    .map(|parent| parent.join(".inline"))
            })
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!("runinator-code-{}", std::process::id()))
            });
        fs::create_dir_all(&base).map_err(invalid)?;
        let cache = file(&base.join(".cache.lock"))?;
        let deadline = Instant::now() + Duration::from_secs(timeout.max(1) as u64);
        lock(&cache, false, deadline, token)?;
        let key =
            runinator_hash::sha256_hex(format!("{}:{source}", language.canonical()).as_bytes());
        let directory = base.join(&key);
        let lease = file(&base.join(format!("{key}.lock")))?;
        let exclusive = loop {
            let ready = directory.join(language.source_filename()).is_file();
            check_deadline(deadline, token)?;
            match if ready {
                FileExt::try_lock_shared(&lease)
            } else {
                lease.try_lock_exclusive()
            } {
                Ok(()) => break !ready,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Err(error) => return Err(invalid(error)),
            }
        };
        if !directory.join(language.source_filename()).is_file() {
            let temporary = base.join(format!(".source-{}", uuid::Uuid::new_v4().simple()));
            fs::create_dir(&temporary).map_err(invalid)?;
            let publish = (|| {
                use std::io::Write;
                let mut file =
                    File::create(temporary.join(language.source_filename())).map_err(invalid)?;
                file.write_all(source.as_bytes()).map_err(invalid)?;
                file.sync_all().map_err(invalid)?;
                fs::rename(&temporary, &directory).map_err(invalid)
            })();
            if publish.is_err() {
                let _ = fs::remove_dir_all(&temporary);
            }
            publish?;
        }
        if fs::read_to_string(directory.join(language.source_filename())).map_err(invalid)?
            != source
        {
            return Err(INVALID_CODE.error("inline source digest collision"));
        }
        if exclusive {
            FileExt::unlock(&lease).map_err(invalid)?;
            lock(&lease, false, deadline, token)?;
        }
        fs::write(directory.join(".used"), []).map_err(invalid)?;
        FileExt::unlock(&cache).map_err(invalid)?;
        let result = Self {
            directory,
            lease,
            cache,
        };
        result.evict()?;
        Ok(result)
    }
    fn evict(&self) -> Result<(), SendableError> {
        if self.cache.try_lock_exclusive().is_err() {
            return Ok(());
        }
        let base = self
            .directory
            .parent()
            .ok_or_else(|| INVALID_CODE.error("inline source cache has no parent"))?;
        let capacity = runinator_platform::env::parse::<u64>("RUNINATOR_CODE_SOURCE_CACHE_BYTES")
            .unwrap_or(64 * 1024 * 1024);
        let mut entries = Vec::new();
        for entry in fs::read_dir(base).map_err(invalid)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !runinator_hash::is_valid_lowercase_hex(&name) || !entry.path().is_dir() {
                continue;
            }
            let size = fs::read_dir(entry.path())
                .map_err(invalid)?
                .flatten()
                .filter_map(|file| file.metadata().ok())
                .map(|metadata| metadata.len())
                .sum::<u64>();
            let used = fs::metadata(entry.path().join(".used"))
                .and_then(|metadata| metadata.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            entries.push((used, size, name, entry.path()));
        }
        let mut bytes = entries.iter().map(|entry| entry.1).sum::<u64>();
        entries.sort_by_key(|entry| entry.0);
        for (_, size, name, path) in entries {
            if bytes <= capacity {
                break;
            }
            let lease = file(&base.join(format!("{name}.lock")))?;
            if lease.try_lock_exclusive().is_err() {
                continue;
            }
            if fs::remove_dir_all(path).is_ok() {
                bytes = bytes.saturating_sub(size);
            }
        }
        FileExt::unlock(&self.cache).map_err(invalid)
    }
}
impl Drop for InlinePackage {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.lease);
        let _ = self.evict();
    }
}
fn file(path: &Path) -> Result<File, SendableError> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(invalid)
}
fn lock(
    file: &File,
    exclusive: bool,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<(), SendableError> {
    loop {
        check_deadline(deadline, token)?;
        match if exclusive {
            file.try_lock_exclusive()
        } else {
            FileExt::try_lock_shared(file)
        } {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(error) => return Err(invalid(error)),
        }
    }
}
fn check_deadline(deadline: Instant, token: &CancellationToken) -> Result<(), SendableError> {
    if token.is_cancelled() {
        return Err(runinator_package_runtime::errors::INVOCATION_CANCELED
            .error("inline source staging canceled"));
    }
    if Instant::now() >= deadline {
        return Err(runinator_package_runtime::errors::INVOCATION_TIMEOUT
            .error("inline source staging timed out"));
    }
    Ok(())
}
fn invalid(error: std::io::Error) -> SendableError {
    INVALID_CODE.error(error.to_string())
}
