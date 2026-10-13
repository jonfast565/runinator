use super::*;
use runinator_models::packages::PackageSchemaRequest;

fn request() -> PackageSchemaRequest {
    PackageSchemaRequest {
        manifest: serde_json::from_str(MANIFEST).unwrap(),
        sources: std::collections::BTreeMap::from([("src/images.py".into(),
            "def resize(source: str, count: int = 2) -> str:\n    raise RuntimeError('must never execute')\ndef inspect() -> None: pass\n".into())]),
    }
}

#[tokio::test]
async fn schema_regeneration_requires_manage_scope_and_respects_action_ceilings() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("schema-edit").await;
    published(&db, &blobs, &root).await;
    let user = db
        .create_user("schema-editor".into(), None, None)
        .await
        .unwrap()
        .id
        .unwrap();
    let mut ctx = user_ctx(user);
    let (status, _) = crate::handlers::packages::regenerate_package_schema::<SqliteDb>(
        Extension(db.clone()),
        code_packages(&db, &blobs),
        Extension(ctx.clone()),
        ValidatedJson(request()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    ctx.platform_role = Some(runinator_models::rbac::PlatformRole::Admin);
    ctx.action_ceiling = vec![runinator_models::rbac::Action::Run];
    let (status, _) = crate::handlers::packages::regenerate_package_schema::<SqliteDb>(
        Extension(db.clone()),
        code_packages(&db, &blobs),
        Extension(ctx),
        ValidatedJson(request()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}

#[tokio::test]
#[ignore = "requires staged managed Python or RUNINATOR_PYTHON"]
async fn schema_regeneration_updates_function_contracts_without_publishing_or_running_source() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("schema-success").await;
    let (status, body) = crate::handlers::packages::regenerate_package_schema::<SqliteDb>(
        Extension(db.clone()),
        code_packages(&db, &blobs),
        Extension(admin_ctx()),
        ValidatedJson(request()),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        serde_json::to_string(&body.0).unwrap()
    );
    let ApiResponse::JsonValue(response) = body.0 else {
        panic!("schema result missing")
    };
    let result: runinator_models::packages::PackageSchemaResult = response.decode().unwrap();
    let version =
        NewPackageVersion::from_manifest(result.manifest, format!("sha256:{}", "0".repeat(64)))
            .unwrap();
    let resize = version
        .exports
        .iter()
        .find(|item| item.name == "resize")
        .unwrap();
    assert_eq!(resize.input.len(), 2);
    assert_eq!(resize.output[0].name, "result");
    assert!(result.sdk_sources.contains_key("runinator_sdk/__init__.py"));
    assert!(
        db.fetch_package(None, Some(PACKAGE_NAMESPACE), "image-tools")
            .await
            .unwrap()
            .is_none()
    );
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}
