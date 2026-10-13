//! Retired native providers must remain published, callable, and editable before workers register.

use super::*;

// Action names from the retired Rust contracts. New exports may be added without losing these.
const MIGRATED_PROVIDERS: &[(&str, &str, &[&str])] = &[
    ("approval", "approval", &["request"]),
    ("aws", "aws", &["dynamo_dump"]),
    (
        "db",
        "db",
        &["execute", "inspect", "provision", "query", "script"],
    ),
    ("email", "email", &["notify", "send"]),
    (
        "git",
        "git",
        &[
            "archive_patch",
            "attempt_worktree",
            "branch",
            "capture_revision",
            "cleanup",
            "commit",
            "diff",
            "prepare_checkout",
            "promote_revision",
            "push",
            "worktree",
        ],
    ),
    (
        "github",
        "github",
        &[
            "add_assignees",
            "add_comment",
            "checks",
            "checks_summary",
            "comments",
            "create_pr",
            "dispatch",
            "ensure_comment",
            "ensure_pr",
            "exact_revision_check_summary",
            "merge_pr",
            "request_reviewers",
            "rerequest_check",
            "rerun_workflow",
            "reviews",
            "workflow_runs",
        ],
    ),
    ("github-cli", "github_cli", &["api", "graphql", "run"]),
    ("http", "http", &["request"]),
    (
        "jira",
        "jira",
        &[
            "comment",
            "comments",
            "ensure_comment",
            "ensure_transition",
            "fetch",
            "poll",
            "search",
            "transition",
        ],
    ),
    ("slack", "slack", &["send_message"]),
];

#[tokio::test]
async fn bootstrap_exposes_every_migrated_provider_as_an_editable_python_package() {
    let (db, db_path) = test_db().await;
    let db = Arc::new(db);
    let (root, blobs, blob_root) = fixture("python-baselines").await;
    let service = code_packages(&db, &blobs);
    service.0.bootstrap().await.unwrap();

    let (status, Json(response)) = crate::handlers::packages::get_packages::<SqliteDb>(
        Extension(db.clone()),
        service.clone(),
        Extension(admin_ctx()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ApiResponse::CodePackageList(packages) = response else {
        panic!("expected the Packages list");
    };
    let (status, Json(response)) = crate::handlers::packages::get_package_catalog::<SqliteDb>(
        Extension(db.clone()),
        service.clone(),
        Extension(admin_ctx()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ApiResponse::PackageCatalog(catalog) = response else {
        panic!("expected the published export catalog");
    };

    for &(package_name, provider_name, original_actions) in MIGRATED_PROVIDERS {
        let package = packages
            .iter()
            .find(|package| {
                package.namespace.as_deref() == Some("runinator.builtin")
                    && package.name == package_name
            })
            .unwrap_or_else(|| panic!("{package_name} is missing from Packages"));
        assert!(package.archived_at.is_none());
        assert_eq!(package.latest_version, Some(1));

        let (status, Json(response)) = crate::handlers::packages::get_package::<SqliteDb>(
            Extension(db.clone()),
            service.clone(),
            Extension(admin_ctx()),
            Path(package.qualified_name()),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{package_name}");
        let ApiResponse::CodePackage(detail) = response else {
            panic!("expected source releases for {package_name}");
        };
        assert_eq!(detail.versions.len(), 1, "{package_name}");
        let version = &detail.versions[0];
        assert_eq!(version.runtime.runtime, "python3.14.7", "{package_name}");
        assert_eq!(
            version.runtime.execution,
            runinator_models::packages::PackageExecutionMode::Host,
            "{package_name}"
        );

        let exports: Vec<_> = catalog
            .iter()
            .filter(|entry| entry.package_id == package.id)
            .collect();
        assert_eq!(exports.len(), detail.exports.len(), "{package_name}");
        for entry in &exports {
            assert_eq!(entry.provider_name(), provider_name, "{package_name}");
            assert_eq!(entry.artifact_digest, version.artifact_digest);
            assert!(entry.is_promoted(), "{package_name}.{}", entry.export_name);
        }
        for action in original_actions {
            assert!(
                exports.iter().any(|entry| {
                    entry.matches_call(provider_name, action)
                        && entry.matches_call(
                            &format!("packages.runinator.builtin.{package_name}"),
                            action,
                        )
                }),
                "{provider_name}.{action} lost its published package binding"
            );
        }

        // The editor must receive the complete Python source and SDK, not just its metadata.
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../packages/builtin")
            .join(provider_name);
        let source = PackageSource::load(&directory).unwrap();
        assert_eq!(
            source.archive.digest, version.artifact_digest,
            "{package_name}"
        );
        let response = crate::handlers::packages::download_package_artifact::<SqliteDb>(
            Extension(db.clone()),
            service.clone(),
            Extension(admin_ctx()),
            Path(version.artifact_digest.clone()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK, "{package_name}");
        let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024 * 1024)
            .await
            .unwrap();
        assert_eq!(bytes.as_ref(), source.archive.bytes, "{package_name}");
    }

    for name in ["ai-command", "console", "local", "std", "workspace"] {
        let package = packages
            .iter()
            .find(|package| {
                package.namespace.as_deref() == Some("runinator.builtin") && package.name == name
            })
            .unwrap_or_else(|| panic!("retained Rust package {name} is missing from Packages"));
        let detail = service
            .0
            .fetch_package_detail(None, Some("runinator.builtin"), name)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(detail.versions[0].runtime.runtime, "rust1.98.1", "{name}");
        assert!(catalog.iter().any(|entry| entry.package_id == package.id));
    }

    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(blob_root);
    let _ = std::fs::remove_file(db_path);
}
