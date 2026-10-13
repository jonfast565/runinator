#[allow(unused_imports)]
use super::*;

/// Downloads and verifies immutable package archives, then leases staged source directories.
pub struct PackageCache {
    pub(super) client: Arc<dyn PackageArtifactSource>,
    pub(super) root: PathBuf,
    pub(super) capacity_bytes: u64,
}

impl PackageCache {
    pub fn new(client: impl PackageArtifactSource + 'static) -> Self {
        let root = app_data::app_data_path("worker/packages")
            .unwrap_or_else(|_| std::env::temp_dir().join("runinator-worker-packages"));
        Self {
            client: Arc::new(client),
            root,
            capacity_bytes: DEFAULT_CACHE_BYTES,
        }
    }

    pub fn with_root(client: impl PackageArtifactSource + 'static, root: PathBuf) -> Self {
        Self {
            client: Arc::new(client),
            root,
            capacity_bytes: DEFAULT_CACHE_BYTES,
        }
    }

    pub fn with_capacity(mut self, capacity_bytes: u64) -> Self {
        self.capacity_bytes = capacity_bytes;
        self
    }

    /// the directory a digest's code is staged in, downloading and unpacking it if needed.
    pub async fn stage(&self, digest: &str) -> Result<StagedPackage, SendableError> {
        use fs2::FileExt;
        if !is_valid_digest(digest) {
            return Err(
                FUNCTION_UNTRUSTED_ARCHIVE.error(format!("'{digest}' is not a sha256 digest"))
            );
        }
        let hex = hex_part(digest);
        std::fs::create_dir_all(&self.root)
            .map_err(|error| FUNCTION_STAGING_FAILED.error(error.to_string()))?;
        let staged = self.root.join(hex);
        {
            let _cache_lock = self.acquire_cache_lock().await?;
            if let Some(package) = self.verified_package(digest, &staged)? {
                return Ok(package);
            }
        }

        let bytes = self.client.download_package_artifact(digest).await?;
        if bytes.len() as u64 > MAX_ARCHIVE_BYTES {
            return Err(FUNCTION_STAGING_FAILED.error(format!(
                "artifact {digest} is {} bytes, over the {MAX_ARCHIVE_BYTES} limit",
                bytes.len()
            )));
        }
        // the digest is re-derived from what actually arrived. everything downstream — the pinning
        // guarantee, the cache key, "this workflow runs exactly this code" — rests on the bytes
        // matching, and trusting the server to have checked would make this the one place a
        // corrupted or substituted archive could enter execution unnoticed.
        let actual = runinator_hash::digest_from_hex(&sha256_hex(&bytes));
        if actual != digest {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "artifact bytes hash to {actual}, not the requested {digest}"
            )));
        }

        // Another request may have published these bytes while this download was in flight.
        // Recheck before taking an exclusive source lease or replacing any directory.
        let _cache_lock = self.acquire_cache_lock().await?;
        if let Some(package) = self.verified_package(digest, &staged)? {
            return Ok(package);
        }
        let lease = self.lock_file(&format!(".{hex}.lock"))?;
        lease
            .try_lock_exclusive()
            .map_err(|error| FUNCTION_STAGING_FAILED.error(error.to_string()))?;
        unpack(&bytes, &staged)?;
        let source_digest = runinator_package_runtime::source_digest(&staged)
            .map_err(|error| FUNCTION_UNTRUSTED_ARCHIVE.error(error.to_string()))?;
        let receipt = serde_json::json!({"digest": digest, "source_digest": source_digest});
        std::fs::write(staged.join(READY_MARKER), receipt.to_string()).map_err(|err| {
            FUNCTION_STAGING_FAILED.error(format!("failed to mark {digest} staged: {err}"))
        })?;
        debug!(digest = %digest, path = %staged.display(), "staged package");
        self.evict_to_fit(0);
        FileExt::unlock(&lease)
            .map_err(|error| FUNCTION_STAGING_FAILED.error(error.to_string()))?;
        FileExt::try_lock_shared(&lease)
            .map_err(|error| FUNCTION_STAGING_FAILED.error(error.to_string()))?;
        Ok(StagedPackage {
            path: staged,
            lease,
            root: self.root.clone(),
            capacity_bytes: self.capacity_bytes,
        })
    }

    async fn acquire_cache_lock(&self) -> Result<std::fs::File, SendableError> {
        let lock = self.lock_file(".cache.lock")?;
        loop {
            match fs2::FileExt::try_lock_exclusive(&lock) {
                Ok(()) => return Ok(lock),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                Err(error) => return Err(FUNCTION_STAGING_FAILED.error(error.to_string())),
            }
        }
    }

    // Called only while the global cache lock protects verification and lease acquisition.
    fn verified_package(
        &self,
        digest: &str,
        staged: &Path,
    ) -> Result<Option<StagedPackage>, SendableError> {
        let receipt = std::fs::read(staged.join(READY_MARKER))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        let Some(receipt) = receipt.filter(|receipt| {
            receipt.get("digest").and_then(|value| value.as_str()) == Some(digest)
        }) else {
            return Ok(None);
        };
        let actual = runinator_package_runtime::source_digest(staged)
            .map_err(|error| FUNCTION_UNTRUSTED_ARCHIVE.error(error.to_string()))?;
        if receipt
            .get("source_digest")
            .and_then(|value| value.as_str())
            != Some(actual.as_str())
        {
            return Ok(None);
        }
        let lease = self.lock_file(&format!(".{}.lock", hex_part(digest)))?;
        fs2::FileExt::try_lock_shared(&lease)
            .map_err(|error| FUNCTION_STAGING_FAILED.error(error.to_string()))?;
        let _ = filetime_touch(&staged.join(READY_MARKER));
        debug!(digest = %digest, "verified package already staged");
        Ok(Some(StagedPackage {
            path: staged.to_owned(),
            lease,
            root: self.root.clone(),
            capacity_bytes: self.capacity_bytes,
        }))
    }

    fn lock_file(&self, name: &str) -> Result<std::fs::File, SendableError> {
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.root.join(name))
            .map_err(|error| FUNCTION_STAGING_FAILED.error(error.to_string()))
    }

    // Evict unleased entries by use time. Active invocations retain their verified source trees.
    pub(super) fn evict_to_fit(&self, incoming: u64) {
        evict_to_fit(&self.root, self.capacity_bytes, incoming);
    }
}

pub(super) fn evict_to_fit(root: &Path, capacity_bytes: u64, incoming: u64) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut staged: Vec<(SystemTime, u64, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| {
            let path = entry.path();
            let used = last_used(&path);
            (used, directory_size(&path), path)
        })
        .collect();
    let mut total: u64 = staged.iter().map(|(_, size, _)| size).sum();
    if total + incoming <= capacity_bytes {
        return;
    }
    staged.sort_by_key(|(used, _, _)| *used);
    for (_, size, path) in staged {
        if total + incoming <= capacity_bytes {
            break;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(lease) = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join(format!(".{name}.lock")))
        else {
            continue;
        };
        if fs2::FileExt::try_lock_exclusive(&lease).is_err() {
            continue;
        }
        if std::fs::remove_dir_all(&path).is_ok() {
            total = total.saturating_sub(size);
            debug!(path = %path.display(), "evicted staged package");
        }
    }
}
