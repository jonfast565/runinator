use std::sync::Arc;

use runinator_blob_core::BlobStore;

use crate::ServerBootstrapError;

/// Request the process's object store and optionally reconcile its buckets on startup.
#[derive(Debug, Clone, Copy)]
pub struct BlobRequest {
    pub ensure_buckets: bool,
}

impl BlobRequest {
    pub(super) async fn build(self) -> Result<Arc<dyn BlobStore>, ServerBootstrapError> {
        let store = runinator_blob::from_env()
            .await
            .map_err(ServerBootstrapError::Blob)?;
        if !self.ensure_buckets {
            return Ok(store);
        }
        runinator_blob::ensure_buckets(&store)
            .await
            .map_err(ServerBootstrapError::Blob)?;
        Ok(store)
    }
}
