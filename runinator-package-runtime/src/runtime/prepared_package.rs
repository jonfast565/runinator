use crate::{
    InvocationRequest,
    errors::{INVOCATION_CANCELED, INVOCATION_TIMEOUT, PACKAGE_UNREADABLE},
};
use fs2::FileExt;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// holds a shared lease for the entire invocation.
#[derive(Debug)]
pub struct PreparedPackage {
    pub directory: PathBuf,
    pub lease: File,
    cache_lock: File,
}

impl PreparedPackage {
    pub fn prepare_with(
        request: &InvocationRequest,
        identity: &str,
        deadline: Instant,
        token: &CancellationToken,
        valid: impl Fn(&Path) -> bool,
        prepare: impl FnOnce(&Path) -> Result<(), SendableError>,
    ) -> Result<Self, SendableError> {
        let source = crate::source_digest(&request.package_path)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        let handler = if request.runtime.command.is_empty()
            || request
                .runtime
                .prepare
                .iter()
                .flatten()
                .any(|argument| argument.contains("{handler}"))
        {
            &request.handler
        } else {
            ""
        };
        let adapter = crate::languages::adapter_for_request(request)?;
        let files = runinator_package_sdk::runtime_files(&request.runtime)
            .map_err(|error| crate::errors::INVALID_REQUEST.error(error))?;
        let sdk = serde_json::to_vec(files)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        let adapter_identity = format!(
            "{}:{}:{}:{}",
            runinator_hash::sha256_hex(&adapter.preparation_identity()),
            runinator_hash::sha256_hex(&sdk),
            serde_json::to_string(&adapter.preparation("/adapter", "/environment"))
                .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?,
            serde_json::to_string(&adapter.prepared_command("/adapter", "/environment"))
                .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?
        );
        let foreign = crate::runtime::foreign_settings(request)?
            .map(|settings| serde_json::to_string(&settings.toolchain))
            .transpose()
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?
            .unwrap_or_default();
        let inputs = format!(
            "{source}:{handler}:{identity}:{adapter_identity}:{foreign}:{}:{}:{}:{}",
            serde_json::to_string(&request.runtime)
                .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?,
            std::env::consts::OS,
            std::env::consts::ARCH,
            env!("CARGO_PKG_VERSION")
        );
        let key = runinator_hash::sha256_hex(inputs.as_bytes());
        let base = request
            .package_path
            .parent()
            .unwrap_or(Path::new("."))
            .join(".prepared");
        fs::create_dir_all(&base).map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        let cache_lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(base.join(".cache.lock"))
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        loop {
            if token.is_cancelled() {
                return Err(INVOCATION_CANCELED.error("package preparation canceled"));
            }
            if Instant::now() >= deadline {
                return Err(INVOCATION_TIMEOUT.error("package preparation deadline expired"));
            }
            match FileExt::try_lock_shared(&cache_lock) {
                Ok(()) => break,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Err(error) => return Err(PACKAGE_UNREADABLE.error(error.to_string())),
            }
        }
        let directory = base.join(&key);
        let mut observer = crate::preparation_observer::PreparationObserver::start(
            request,
            &key,
            directory.clone(),
            token,
            deadline,
        );
        let lease = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(base.join(format!("{key}.lock")))
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        let mut exclusive = loop {
            if token.is_cancelled() {
                return Err(INVOCATION_CANCELED.error("package preparation canceled"));
            }
            if Instant::now() >= deadline {
                return Err(INVOCATION_TIMEOUT.error("package preparation deadline expired"));
            }
            let ready = directory.join(".ready").is_file();
            match if ready {
                FileExt::try_lock_shared(&lease)
            } else {
                lease.try_lock_exclusive()
            } {
                Ok(()) => break !ready,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Err(error) => return Err(PACKAGE_UNREADABLE.error(error.to_string())),
            }
        };
        if !exclusive && !valid(&directory) {
            FileExt::unlock(&lease).map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
            loop {
                if token.is_cancelled() {
                    return Err(INVOCATION_CANCELED.error("package preparation canceled"));
                }
                if Instant::now() >= deadline {
                    return Err(INVOCATION_TIMEOUT.error("package preparation deadline expired"));
                }
                match lease.try_lock_exclusive() {
                    Ok(()) => break,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20))
                    }
                    Err(error) => return Err(PACKAGE_UNREADABLE.error(error.to_string())),
                }
            }
            exclusive = true;
            if !valid(&directory) {
                let _ = fs::remove_file(directory.join(".ready"));
            }
        }
        let cache_hit = directory.join(".ready").is_file();
        if !cache_hit {
            if let Some(observer) = observer.as_mut() {
                observer.building();
            }
            // Virtual environments contain absolute interpreter paths. Build at the final location
            // under the exclusive lease and atomically publish the ready marker instead of moving it.
            if directory.exists() {
                cleanup_image(&directory)?;
                fs::remove_dir_all(&directory)
                    .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
            }
            let temporary = directory.clone();
            fs::create_dir_all(&temporary)
                .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
            let preparation = (|| {
                prepare(&temporary)?;
                if token.is_cancelled() {
                    return Err(INVOCATION_CANCELED
                        .error("package preparation canceled before publishing readiness"));
                }
                if Instant::now() >= deadline {
                    return Err(INVOCATION_TIMEOUT
                        .error("package preparation expired before publishing readiness"));
                }
                if crate::source_digest(&request.package_path)
                    .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?
                    != source
                {
                    return Err(PACKAGE_UNREADABLE.error("preparation modified the immutable package source; write build output to {environment}"));
                }
                use std::io::Write;
                let mut marker = File::create(temporary.join(".ready.partial"))
                    .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
                marker
                    .write_all(inputs.as_bytes())
                    .and_then(|_| marker.sync_all())
                    .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
                if token.is_cancelled() {
                    return Err(INVOCATION_CANCELED
                        .error("package preparation canceled before publishing readiness"));
                }
                if Instant::now() >= deadline {
                    return Err(INVOCATION_TIMEOUT
                        .error("package preparation expired before publishing readiness"));
                }
                fs::rename(temporary.join(".ready.partial"), temporary.join(".ready"))
                    .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))
            })();
            if preparation.is_err() && cleanup_image(&temporary).is_ok() {
                let _ = fs::remove_dir_all(&temporary);
            }
            if let Err(error) = &preparation
                && let Some(observer) = observer.as_mut()
            {
                observer.failed(error);
            }
            preparation?;
        }
        if exclusive {
            FileExt::unlock(&lease).map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
            FileExt::lock_shared(&lease)
                .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        }
        fs::write(directory.join(".used"), [])
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        FileExt::unlock(&cache_lock)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        evict(&base, &cache_lock)?;
        if let Some(observer) = observer.as_mut() {
            observer.ready(cache_hit);
        }
        Ok(Self {
            directory,
            lease,
            cache_lock,
        })
    }
}

impl Drop for PreparedPackage {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.lease);
        if let Some(base) = self.directory.parent() {
            let _ = evict(base, &self.cache_lock);
        }
    }
}

fn evict(base: &Path, cache_lock: &File) -> Result<(), SendableError> {
    let capacity = runinator_platform::env::parse::<u64>("RUNINATOR_PACKAGE_PREPARED_CACHE_BYTES")
        .unwrap_or(16 * 1024 * 1024 * 1024);
    evict_with_capacity(base, cache_lock, capacity)
}

pub(super) fn evict_with_capacity(
    base: &Path,
    cache_lock: &File,
    capacity: u64,
) -> Result<(), SendableError> {
    if cache_lock.try_lock_exclusive().is_err() {
        return Ok(());
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(base)
        .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?
        .flatten()
    {
        if !entry.path().is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let image_size = fs::read(path.join(".container-image"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|info| info["size_bytes"].as_u64())
            .unwrap_or(0);
        let size = directory_size(&path).saturating_add(image_size);
        let used = fs::metadata(path.join(".used"))
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        entries.push((used, size, path));
    }
    let mut total = entries.iter().map(|(_, size, _)| size).sum::<u64>();
    entries.sort_by_key(|(used, _, _)| *used);
    for (_, size, path) in entries {
        if total <= capacity {
            break;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let lease = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(base.join(format!("{name}.lock")))
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        if lease.try_lock_exclusive().is_err() {
            continue;
        }
        if cleanup_image(&path).is_err() {
            continue;
        }
        if fs::remove_dir_all(path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
    FileExt::unlock(cache_lock).map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))
}

fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => directory_size(&entry.path()),
            Ok(kind) if kind.is_file() => {
                entry.metadata().map(|metadata| metadata.len()).unwrap_or(0)
            }
            _ => 0,
        })
        .sum()
}

pub(super) fn image_tag(directory: &Path) -> Result<String, SendableError> {
    let parent = directory
        .parent()
        .ok_or_else(|| PACKAGE_UNREADABLE.error("prepared cache has no parent"))?;
    let namespace = runinator_hash::sha256_hex(
        fs::canonicalize(parent)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?
            .to_string_lossy()
            .as_bytes(),
    );
    let key = directory
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|key| runinator_hash::is_valid_lowercase_hex(key))
        .ok_or_else(|| PACKAGE_UNREADABLE.error("prepared cache key is invalid"))?;
    Ok(format!(
        "runinator-package-prepared:{}{key}",
        &namespace[..16]
    ))
}
fn cleanup_image(directory: &Path) -> Result<(), SendableError> {
    let Ok(bytes) = fs::read(directory.join(".container-image")) else {
        return Ok(());
    };
    let info: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
    let Some(tag) = info["tag"].as_str() else {
        return Ok(());
    };
    if tag != image_tag(directory)? {
        return Err(
            PACKAGE_UNREADABLE.error("prepared image tag does not belong to this cache entry")
        );
    }
    let runner = runinator_sandbox::DockerRunner::new();
    runner
        .remove_preparation_builders(tag)
        .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
    if runner
        .image_exists(
            tag,
            Duration::from_secs(5),
            &runinator_sandbox::never_cancelled(),
        )
        .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?
    {
        runner
            .remove_image(tag)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
    }
    Ok(())
}
