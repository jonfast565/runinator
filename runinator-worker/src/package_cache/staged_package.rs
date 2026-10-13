use std::{fs::File, path::PathBuf};

/// A verified source directory with an active invocation lease.
#[derive(Debug)]
pub struct StagedPackage {
    pub path: PathBuf,
    pub(super) lease: File,
    pub(super) root: PathBuf,
    pub(super) capacity_bytes: u64,
}

impl std::ops::Deref for StagedPackage {
    type Target = std::path::Path;
    fn deref(&self) -> &Self::Target {
        &self.path
    }
}
impl PartialEq for StagedPackage {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}
impl Drop for StagedPackage {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.lease);
        let Ok(cache_lock) = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.root.join(".cache.lock"))
        else {
            return;
        };
        // A concurrent publication performs its own eviction. Never block an executor thread
        // during lease release while that operation owns the global cache lock.
        if fs2::FileExt::try_lock_exclusive(&cache_lock).is_ok() {
            super::cache::evict_to_fit(&self.root, self.capacity_bytes, 0);
        }
    }
}
