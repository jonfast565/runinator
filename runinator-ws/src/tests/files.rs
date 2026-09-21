//! Workflow-file routes receive both their database and application-service extensions.

use super::*;
use axum::{Extension, body::Body, http::Request};
use runinator_blob_core::{BlobStore, FsBlobStore, WORKFLOW_FILE_BUCKET};
use runinator_engine::services::WorkflowFiles;
use runinator_models::{
    auth::AuthContext, licensing::LicenseStatus, operating_profile::OperatingProfile,
};
use runinator_ws_middleware::RuntimePolicy;
use tower::ServiceExt;

#[tokio::test]
async fn workflow_file_library_route_receives_database_extension() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let blob_root = std::env::temp_dir().join(format!("workflow-files-{}", Uuid::now_v7()));
    let blobs = Arc::new(FsBlobStore::open(&blob_root).await.unwrap());
    let files = Arc::new(WorkflowFiles::new(db.clone(), blobs));
    let app = crate::handlers::files::routes(db.clone())
        .layer(Extension(files))
        .layer(Extension(AuthContext::local_owner()));

    let response = app
        .oneshot(
            Request::builder()
                .uri("/workflow_files")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    drop(db);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn library_upload_requires_an_org_only_in_distributed() {
    for (profile, expected) in [
        (OperatingProfile::Personal, StatusCode::CREATED),
        (OperatingProfile::Team, StatusCode::CREATED),
        (OperatingProfile::Distributed, StatusCode::BAD_REQUEST),
    ] {
        let (db, path) = test_db().await;
        let db = Arc::new(db);
        let blob_root = std::env::temp_dir().join(format!("workflow-files-{}", Uuid::now_v7()));
        let blobs = Arc::new(FsBlobStore::open(&blob_root).await.unwrap());
        blobs.create_bucket(WORKFLOW_FILE_BUCKET).await.unwrap();
        let files = Arc::new(WorkflowFiles::new(db.clone(), blobs));
        let policy = Arc::new(RuntimePolicy::new(profile, LicenseStatus::personal()));
        let app = crate::handlers::files::routes(db.clone())
            .layer(Extension(files))
            .layer(Extension(policy))
            .layer(Extension(AuthContext::local_owner()));

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/workflow_files?path=fixtures/input.txt")
                    .body(Body::from("hello"))
                    .unwrap(),
            )
            .await
            .unwrap();

        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            status,
            expected,
            "profile {profile}: {}",
            String::from_utf8_lossy(&body)
        );
        drop(db);
        let _ = std::fs::remove_dir_all(blob_root);
        let _ = std::fs::remove_file(path);
    }
}
