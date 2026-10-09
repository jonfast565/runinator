//! moving provider-produced artifact bytes off the worker.
//!
//! a provider writes its artifacts into the local `artifact_dir` the worker handed it and reports
//! the path. that path means nothing to the web service — it names a directory on this worker — so
//! before the artifact event is published the bytes are uploaded and the URI rewritten to the
//! `blob://` form every replica can read.
//!
//! failure is not fatal: the local path is reported as before, which is exactly today's behavior.
//! an artifact readable only from this worker is worse than one readable from anywhere, but it is
//! much better than failing a node that already did its work.

use std::path::Path;
use std::sync::Arc;

use runinator_api::capabilities::ArtifactContentUploader;
use runinator_comm::EffectCommand;
use runinator_models::runs::EffectArtifact;
use tracing::{debug, warn};

/// the largest artifact this will read into memory to upload. beyond it the local path is kept, on
/// the grounds that a worker quietly buffering a multi-gigabyte file is a worse failure than an
/// artifact that stays where the provider wrote it.
pub const MAX_UPLOAD_BYTES: u64 = 256 * 1024 * 1024;

/// uploads artifact bytes to the web service so they outlive this worker.
pub struct ArtifactUploader {
    client: Arc<dyn ArtifactContentUploader>,
}

impl ArtifactUploader {
    pub fn new(client: impl ArtifactContentUploader + 'static) -> Arc<Self> {
        Arc::new(Self {
            client: Arc::new(client),
        })
    }

    /// The blob upload is attributed to the effect; no node-run row is created or required.
    pub async fn relocate_effect(&self, command: &EffectCommand, artifact: &mut EffectArtifact) {
        self.relocate_for_execution(command.workflow_run_id, command.effect_id, artifact)
            .await;
    }

    async fn relocate_for_execution(
        &self,
        workflow_run_id: uuid::Uuid,
        execution_id: uuid::Uuid,
        artifact: &mut EffectArtifact,
    ) {
        let path = Path::new(&artifact.uri);
        // A URI that is not a local file is already durable (or is a reference chosen by the provider).
        // either way it is not ours to rewrite.
        if !path.is_absolute() {
            return;
        }
        let metadata = match tokio::fs::metadata(path).await {
            Ok(metadata) if metadata.is_file() => metadata,
            _ => return,
        };
        if metadata.len() > MAX_UPLOAD_BYTES {
            warn!(
                execution_id = %execution_id,
                bytes = metadata.len(),
                "artifact is larger than the upload limit; leaving it on this worker"
            );
            return;
        }
        let path = path.to_path_buf();
        let read = tokio::task::spawn_blocking(move || {
            runinator_platform::filesystem::read_file_limited(&path, MAX_UPLOAD_BYTES as usize)
        })
        .await
        .map_err(std::io::Error::other)
        .and_then(|result| result.map_err(std::io::Error::other));
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(err) => {
                warn!(
                    execution_id = %execution_id,
                    "could not read artifact {}: {err}", artifact.uri
                );
                return;
            }
        };
        let size_bytes = bytes.len() as i64;
        match self
            .client
            .upload_artifact_content(workflow_run_id, &artifact.name, &artifact.mime_type, bytes)
            .await
        {
            Ok(stored) => {
                debug!(
                    execution_id = %execution_id,
                    "relocated artifact {} to {}", artifact.name, stored.uri
                );
                artifact.uri = stored.uri;
                // the provider's reported size is advisory; the bytes actually stored are not.
                artifact.size_bytes = size_bytes;
            }
            Err(err) => {
                warn!(
                    execution_id = %execution_id,
                    "artifact upload failed; keeping the worker-local path: {err}"
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "artifact_upload_tests.rs"]
mod artifact_upload_tests;
