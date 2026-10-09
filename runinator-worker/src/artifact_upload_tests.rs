//! Artifact relocation through an injected content uploader.
use super::*;
use async_trait::async_trait;
use runinator_api::{
    ArtifactContentResponse,
    capabilities::{CapabilityError, CapabilityErrorKind},
};
use std::sync::Mutex;
use uuid::Uuid;

struct Upload {
    run: Uuid,
    fail: bool,
    bytes: Arc<Mutex<Vec<u8>>>,
}

#[async_trait]
impl ArtifactContentUploader for Upload {
    async fn upload_artifact_content(
        &self,
        run: Uuid,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
    ) -> runinator_api::capabilities::CapabilityResult<ArtifactContentResponse> {
        assert_eq!(run, self.run);
        assert_eq!(name, "report");
        assert_eq!(mime, "text/plain");
        *self.bytes.lock().unwrap() = bytes;
        if self.fail {
            return Err(CapabilityError::new(
                CapabilityErrorKind::InvalidResponse,
                "upload unavailable",
            ));
        }
        Ok(ArtifactContentResponse {
            uri: "blob://report".into(),
            size_bytes: 5,
            sha256: "digest".into(),
        })
    }
}

#[tokio::test]
async fn relocation_updates_only_after_a_successful_scoped_upload() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report");
    tokio::fs::write(&path, b"hello").await.unwrap();
    let run = Uuid::new_v4();
    for fail in [true, false] {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let uploader = ArtifactUploader::new(Upload {
            run,
            fail,
            bytes: bytes.clone(),
        });
        let mut artifact = EffectArtifact {
            name: "report".into(),
            mime_type: "text/plain".into(),
            size_bytes: 999,
            uri: path.to_string_lossy().into_owned(),
            metadata: Default::default(),
        };
        uploader
            .relocate_for_execution(run, Uuid::new_v4(), &mut artifact)
            .await;
        assert_eq!(*bytes.lock().unwrap(), b"hello");
        if fail {
            assert_eq!(artifact.uri, path.to_string_lossy());
            assert_eq!(artifact.size_bytes, 999);
        } else {
            assert_eq!(artifact.uri, "blob://report");
            assert_eq!(artifact.size_bytes, 5);
        }
    }
}

#[tokio::test]
async fn oversized_artifacts_keep_the_local_reference_without_uploading() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(MAX_UPLOAD_BYTES + 1)
        .unwrap();
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let run = Uuid::new_v4();
    let uploader = ArtifactUploader::new(Upload {
        run,
        fail: false,
        bytes: bytes.clone(),
    });
    let uri = path.to_string_lossy().into_owned();
    let mut artifact = EffectArtifact {
        name: "report".into(),
        mime_type: "text/plain".into(),
        size_bytes: 999,
        uri: uri.clone(),
        metadata: Default::default(),
    };
    uploader
        .relocate_for_execution(run, Uuid::new_v4(), &mut artifact)
        .await;
    assert_eq!(artifact.uri, uri);
    assert_eq!(artifact.size_bytes, 999);
    assert!(bytes.lock().unwrap().is_empty());
}
