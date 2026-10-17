//! live version contracts drive editor requests and inherit package view permissions.

use super::*;
use runinator_models::providers::ProviderMetadata;
use tower::ServiceExt;

async fn versions(
    db: &Arc<SqliteDb>,
    blobs: &Arc<dyn BlobStore>,
    ctx: AuthContext,
) -> Vec<ProviderMetadata> {
    let (status, Json(response)) = crate::handlers::rexrap::get_package_versions::<SqliteDb>(
        Extension(db.clone()),
        code_packages(db, blobs),
        Extension(ctx),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ApiResponse::ProviderList(providers) = response else {
        panic!("expected package version contracts");
    };
    providers
}

async fn editor_response(providers: &[ProviderMetadata], marked: &str, path: &str) -> Value {
    let cursor = marked.find("<>").unwrap();
    let request = json!({
        "source": marked.replacen("<>", "", 1),
        "cursor_byte": cursor,
        "providers": providers,
        "settings": [],
    });
    let router = axum::Router::new()
        .route(
            "/complete",
            axum::routing::post(crate::handlers::rexrap::complete_rexrap),
        )
        .route(
            "/hover",
            axum::routing::post(crate::handlers::rexrap::hover_rexrap),
        );
    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri(path)
                .method("POST")
                .header("content-type", "application/json")
                .body(axum::body::Body::from(
                    serde_json::to_vec(&request).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn pinned_and_unpromoted_releases_complete_and_hover_using_their_own_contract() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("version-completion").await;
    published(&db, &blobs, &root).await;
    std::fs::write(
        root.join(MANIFEST_FILE),
        MANIFEST.replace("\"source\"", "\"new_source\""),
    )
    .unwrap();
    let source = PackageSource::load(&root).unwrap();
    let service = CodePackages::new(db.clone(), blobs.clone());
    service
        .put_artifact_if_absent(&source.archive.digest, source.archive.bytes.clone())
        .await
        .unwrap();
    let mut request = source.publish_request();
    request.alias = None;
    service.publish(&request).await.unwrap();

    let providers = versions(&db, &blobs, admin_ctx()).await;
    assert_eq!(
        providers
            .iter()
            .map(|provider| provider.name.as_str())
            .collect::<Vec<_>>(),
        [
            "packages.runinator.examples.image-tools@1",
            "packages.runinator.examples.image-tools@2",
            "packages.runinator.examples.image-tools@latest",
        ]
    );
    for (revision, expected, absent) in [(1, "source", "new_source"), (2, "new_source", "source")] {
        let source = format!(
            "namespace runinator.examples workflow \"Pinned\" {{ key pinned import packages {PACKAGE_PATH} @revision({revision}) as images do {{ images.resize(<>) }} }}"
        );
        let response = editor_response(&providers, &source, "/complete").await;
        let labels: Vec<_> = response["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["label"].as_str())
            .collect();
        assert!(labels.contains(&expected), "{labels:?}");
        assert!(!labels.contains(&absent), "{labels:?}");
        let hover = source.replace(
            "images.resize(<>)",
            &format!("images.re<>size({expected}: \"a.png\")"),
        );
        let response = editor_response(&providers, &hover, "/hover").await;
        assert_eq!(
            response["title"].as_str(),
            Some(format!("packages.{PACKAGE_PATH}@{revision}.resize").as_str())
        );
        assert!(response["detail"].as_str().unwrap().contains(expected));
    }
    // `@revision(latest)` follows the promoted alias, never the newer unpromoted release.
    let latest = format!(
        "namespace runinator.examples workflow \"Latest\" {{ key latest_pin import packages {PACKAGE_PATH} @revision(latest) as images do {{ images.resize(<>) }} }}"
    );
    let response = editor_response(&providers, &latest, "/complete").await;
    let labels: Vec<_> = response["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["label"].as_str())
        .collect();
    assert!(labels.contains(&"source"), "{labels:?}");
    assert!(!labels.contains(&"new_source"), "{labels:?}");
    // A nonexistent pin cannot borrow the promoted release's signature.
    let unknown = format!(
        "namespace runinator.examples workflow \"Unknown\" {{ key unknown import packages {PACKAGE_PATH} @revision(99) as images do {{ images.resize(<>) }} }}"
    );
    let response = editor_response(&providers, &unknown, "/complete").await;
    assert!(response["items"].as_array().unwrap().is_empty());

    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}

#[tokio::test]
async fn version_contracts_require_live_view_grants_and_respect_action_ceilings() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("version-view").await;
    published(&db, &blobs, &root).await;
    let package = db
        .fetch_package(None, Some(PACKAGE_NAMESPACE), "image-tools")
        .await
        .unwrap()
        .unwrap();
    let viewer = db
        .create_user("version-viewer".into(), None, None)
        .await
        .unwrap()
        .id
        .unwrap();
    assert!(versions(&db, &blobs, user_ctx(viewer)).await.is_empty());
    let access = db
        .create_grant(Grant {
            resource_type: ResourceType::CodePackage,
            ..grant(package.id, PrincipalType::User, viewer, Permission::View)
        })
        .await
        .unwrap();
    // the exact release plus its promoted `@latest` contract.
    assert_eq!(versions(&db, &blobs, user_ctx(viewer)).await.len(), 2);
    let mut restricted = user_ctx(viewer);
    restricted.action_ceiling = vec![runinator_models::rbac::Action::Run];
    assert!(versions(&db, &blobs, restricted).await.is_empty());
    db.revoke_grant(access.id.unwrap()).await.unwrap();
    assert!(versions(&db, &blobs, user_ctx(viewer)).await.is_empty());
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}
