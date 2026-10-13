use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{Notify, Semaphore};

pub(super) struct WaitingArtifactSource {
    pub(super) archives: std::collections::BTreeMap<String, Vec<u8>>,
    pub(super) delayed_digest: String,
    pub(super) started: Arc<Notify>,
    pub(super) released: Arc<Semaphore>,
    pub(super) calls: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl PackageArtifactSource for WaitingArtifactSource {
    async fn download_package_artifact(
        &self,
        digest: &str,
    ) -> runinator_api::capabilities::CapabilityResult<Vec<u8>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if digest == self.delayed_digest {
            self.started.notify_one();
            self.released.acquire().await.unwrap().forget();
        }
        self.archives.get(digest).cloned().ok_or_else(|| {
            runinator_api::capabilities::CapabilityError::new(
                runinator_api::capabilities::CapabilityErrorKind::InvalidResponse,
                "unknown test artifact",
            )
        })
    }
}
