//! saving REXRAP source binds exact-revision package imports, which is the form the decompiler
//! writes, so a decompile -> save round trip from the command center succeeds.

use super::*;

use runinator_engine::services::{CatalogOperations, WorkflowAuthoring};

#[tokio::test]
async fn rexrap_save_binds_an_exact_revision_package_import() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("rexrap-import").await;
    published(&db, &blobs, &root).await;
    let (tx, _rx) = tokio::sync::broadcast::channel(64);
    let events = crate::events::EventBus::new(tx, Arc::new(InMemoryBroker::new()));
    let source = r#"
        namespace acme.media {
            workflow "Thumbnails" v1 {
                key thumbnails

                import packages runinator.examples.image-tools @revision(1) as tools

                do {
                    let out = tools.resize(source: "s3://bucket/image.png")
                }
            }
        }
    "#;

    let (status, Json(response)) = crate::handlers::rexrap::import_rexrap(
        Extension(db.clone()),
        Extension(Arc::new(CatalogOperations::new(db.clone()))),
        Extension(Arc::new(WorkflowAuthoring::new(
            db.clone(),
            events.publisher(),
        ))),
        code_packages(&db, &blobs),
        Extension(admin_ctx()),
        ValidatedJson(crate::handlers::rexrap::ImportRexRapRequest {
            source: source.into(),
            enabled: true,
            workflow_id: None,
            triggers: Vec::new(),
        }),
    )
    .await;

    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        serde_json::to_string(&response).unwrap()
    );
    let _ = std::fs::remove_file(db_path);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
}
