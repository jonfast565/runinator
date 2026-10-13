//! source downloads inherit live package grants and preserve complete immutable archives.

use super::*;

#[tokio::test]
async fn human_source_download_requires_a_live_package_view_grant() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("source-view").await;
    published(&db, &blobs, &root).await;
    let source = PackageSource::load(&root).unwrap();
    let package = db
        .fetch_package(None, Some(PACKAGE_NAMESPACE), "image-tools")
        .await
        .unwrap()
        .unwrap();
    let viewer = db
        .create_user("package-source-viewer".into(), None, None)
        .await
        .unwrap()
        .id
        .unwrap();
    let download = async |ctx| {
        crate::handlers::packages::download_package_artifact::<SqliteDb>(
            Extension(db.clone()),
            code_packages(&db, &blobs),
            Extension(ctx),
            Path(source.archive.digest.clone()),
        )
        .await
    };
    assert_eq!(
        download(user_ctx(viewer)).await.status(),
        StatusCode::NOT_FOUND
    );
    let access = db
        .create_grant(Grant {
            resource_type: ResourceType::CodePackage,
            ..grant(package.id, PrincipalType::User, viewer, Permission::View)
        })
        .await
        .unwrap();
    let response = download(user_ctx(viewer)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "private, no-store");
    let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(bytes.as_ref(), source.archive.bytes);
    let mut restricted = user_ctx(viewer);
    restricted.action_ceiling = vec![runinator_models::rbac::Action::Run];
    assert_eq!(download(restricted).await.status(), StatusCode::NOT_FOUND);
    db.revoke_grant(access.id.unwrap()).await.unwrap();
    assert_eq!(
        download(user_ctx(viewer)).await.status(),
        StatusCode::NOT_FOUND
    );
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}

#[tokio::test]
async fn uploading_an_unpublished_archive_does_not_make_it_downloadable() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("source-unpublished").await;
    let source = PackageSource::load(&root).unwrap();
    let (status, _) = crate::handlers::packages::upload_package_artifact::<SqliteDb>(
        Extension(db.clone()),
        code_packages(&db, &blobs),
        Extension(admin_ctx()),
        Path(source.archive.digest.clone()),
        source.archive.bytes.into(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let response = crate::handlers::packages::download_package_artifact::<SqliteDb>(
        Extension(db.clone()),
        code_packages(&db, &blobs),
        Extension(admin_ctx()),
        Path(source.archive.digest),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}
