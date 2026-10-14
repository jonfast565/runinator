use runinator_hash::{digest_from_hex, sha256_hex};
use std::{path::PathBuf, sync::Arc};

use runinator_blob_core::{BlobStore, FsBlobStore, PACKAGE_ARTIFACT_BUCKET};
use runinator_broker_core::{UiEventPublisher, in_memory::InMemoryBroker};
use runinator_database::sqlite::SqliteDb;
use runinator_models::{
    auth::ResourceType,
    bundles::{ExecutionProfileBundleEntry, SettingBundleEntry, SettingsBundle},
    execution_profiles::{
        ExecutionProfileBinding, ExecutionProfileCollectionSpec, ExecutionProfileExposureSpec,
        ExecutionProfilePutRequest, ExecutionProfileSource,
    },
    json,
    packages::{
        NewPackage, NewPackageExport, NewPackageVersion, PROVISIONAL_PACKAGE_VERSION,
        PackageBinding, PackageRuntimeSpec,
    },
    pipelines::{PipelineBundle, PipelineSpec},
    providers::{
        ActionMetadata, ExecutionProfileSupport, ProviderMetadata, ProviderRuntimeMetadata,
    },
    semver::SemVer,
    settings::SettingKind,
    types::RuninatorType,
    value::Value,
    workflows::{WorkflowBundle, WorkflowDefinition, WorkflowGraph},
};
use runinator_store::{
    DatabaseImpl, EngineStore,
    roles::{DefinitionStore, ExecutionProfileStore, PackageStore, RbacStore},
};
use uuid::Uuid;

use super::*;

async fn test_db() -> (Arc<SqliteDb>, PathBuf) {
    let path =
        std::env::temp_dir().join(format!("runinator-pack-operations-{}.db", Uuid::now_v7()));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    (Arc::new(db), path)
}

#[tokio::test]
async fn late_pipeline_failure_rolls_back_settings_and_workflows() {
    let (db, db_path) = test_db().await;
    let blob_root = std::env::temp_dir().join(format!("runinator-pack-blobs-{}", Uuid::now_v7()));
    let blobs = Arc::new(FsBlobStore::open(&blob_root).await.unwrap());
    blobs.create_bucket(PACKAGE_ARTIFACT_BUCKET).await.unwrap();
    let service = PackOperations::new(
        db.clone(),
        blobs,
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
    );
    let function_bytes = b"rollback package".to_vec();
    let function_digest = digest_from_hex(&sha256_hex(&function_bytes));
    let artifact = service
        .stage_package_artifact(&function_digest, function_bytes)
        .await
        .unwrap();
    let packages = vec![NewPackageVersion {
        package: NewPackage {
            name: "pdf".into(),
            namespace: Some("acme.shared".into()),
            description: None,
            org_id: None,
        },
        artifact_digest: function_digest.clone(),
        manifest: runinator_models::json!({"name":"pdf","namespace":"acme.shared","runtime":{"runtime":"python3.13"},"exports":[{"name":"render","handler":"render"}]}),
        runtime: PackageRuntimeSpec::new("python3.13"),
        exports: vec![NewPackageExport {
            implementation: Default::default(),
            name: "render".into(),
            handler: "render".into(),
            description: None,
            input: Vec::new(),
            output: Vec::new(),
            limits: Default::default(),
        }],
        alias: Some("latest".into()),
    }];
    let workflows = WorkflowBundle {
        workflows: vec![WorkflowDefinition {
            output_type: Default::default(),
            id: None,
            name: "Reconcile invoices".into(),
            key: Some("reconcile".into()),
            namespace: Some("acme.billing".into()),
            org_id: None,
            version: SemVer::new(1, 0, 0),
            enabled: true,
            input_type: RuninatorType::Any,
            definition: WorkflowGraph::from_value(json!({
                "start": "start",
                "nodes": [
                    { "id": "start", "kind": "start", "transitions": { "next": { "$node": "done" } } },
                    { "id": "done", "kind": "end" }
                ]
            }))
            .unwrap(),
            created_at: None,
            updated_at: None,
        }],
        triggers: Vec::new(),
    };
    let settings = SettingsBundle {
        settings: vec![SettingBundleEntry {
            scope: "acme.shared".into(),
            name: "api_token".into(),
            value: Value::String("secret".into()),
            schema: None,
            kind: SettingKind::Secret,
            updated_at: None,
            expires_at: None,
        }],
        execution_profiles: vec![ExecutionProfileBundleEntry {
            configuration: ExecutionProfilePutRequest {
                name: "github-default".into(),
                description: String::new(),
                credential_scopes: vec!["github".into()],
                collection: ExecutionProfileCollectionSpec {
                    sources: vec![ExecutionProfileSource::File {
                        path: "~/.gitconfig".into(),
                        target: ".gitconfig".into(),
                    }],
                    ..Default::default()
                },
                exposure: ExecutionProfileExposureSpec::default(),
                enabled: true,
            },
            updated_at: None,
        }],
        version: 1,
    };
    let pipelines = PipelineBundle {
        pipelines: vec![PipelineSpec {
            name: "Broken release".into(),
            key: Some("broken_release".into()),
            namespace: Some("acme.delivery".into()),
            description: None,
            defaults: Default::default(),
            members: vec!["acme.billing.missing".into()],
            links: Vec::new(),
            joins: Vec::new(),
            concurrency: Default::default(),
            metadata: runinator_models::json!({}),
            triggers: Vec::new(),
        }],
    };

    let result = service
        .import_compiled_pack(PackImportRequest {
            contract_override_reason: None,
            workflows,
            settings: Some(&settings),
            pipelines: Some(&pipelines),
            packages: &packages,
            artifacts: &[artifact],
            import_org: None,
            owner: runinator_models::rbac::ScopeRef::PLATFORM,
            created_by: None,
            overwrite: true,
        })
        .await;

    assert!(result.is_err(), "the unresolved pipeline member must fail");
    assert!(db.fetch_workflows().await.unwrap().is_empty());
    assert!(
        db.fetch_package(None, Some("acme.shared"), "pdf")
            .await
            .unwrap()
            .is_none(),
        "a function published before the pipeline failure must roll back"
    );
    assert!(
        db.fetch_package_artifact(&function_digest)
            .await
            .unwrap()
            .is_none(),
        "the staged blob's database descriptor must roll back with the pack"
    );
    assert!(
        db.fetch_setting(
            None,
            SettingKind::Secret,
            "acme.shared".into(),
            "api_token".into(),
        )
        .await
        .unwrap()
        .is_none(),
        "a setting written before the pipeline failure must roll back"
    );
    assert!(
        db.list_execution_profiles(None).await.unwrap().is_empty(),
        "a profile configured before the pipeline failure must roll back"
    );

    let _ = std::fs::remove_file(db_path);
    let _ = std::fs::remove_dir_all(blob_root);
}

#[tokio::test]
async fn portable_pack_preserves_an_unresolved_environment_secret() {
    let (db, db_path) = test_db().await;
    let blob_root = std::env::temp_dir().join(format!("runinator-pack-blobs-{}", Uuid::now_v7()));
    let service = PackOperations::new(
        db,
        Arc::new(FsBlobStore::open(&blob_root).await.unwrap()),
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
    );
    let org_id = Uuid::now_v7();
    let importing_user = Uuid::now_v7();
    let workflow = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "environment secret".into(),
        key: Some("environment-secret".into()),
        namespace: Some("portable".into()),
        org_id: Some(org_id),
        version: SemVer::new(1, 0, 0),
        enabled: true,
        input_type: RuninatorType::Any,
        definition: WorkflowGraph::from_value(json!({
            "start": "start",
            "metadata": { "environment_secret": "secret://github/token" },
            "nodes": [
                { "id": "start", "kind": "start", "transitions": { "next": { "$node": "end" } } },
                { "id": "end", "kind": "end" }
            ]
        }))
        .unwrap(),
        created_at: None,
        updated_at: None,
    };

    let result = service
        .import_compiled_pack(PackImportRequest {
            contract_override_reason: None,
            workflows: WorkflowBundle {
                workflows: vec![workflow],
                triggers: Vec::new(),
            },
            settings: None,
            pipelines: None,
            packages: &[],
            artifacts: &[],
            import_org: Some(org_id),
            owner: runinator_models::rbac::ScopeRef::new(
                runinator_models::rbac::ScopeKind::User,
                Some(importing_user),
            )
            .unwrap(),
            created_by: Some(importing_user),
            overwrite: true,
        })
        .await
        .expect("portable alias remains importable");

    let reference = result.workflows.workflows[0]
        .definition
        .metadata
        .pointer("/artifact_refs/settings/0/reference/id")
        .and_then(Value::as_str)
        .expect("unresolved setting reference");
    assert_eq!(reference, Uuid::nil().to_string());

    let _ = std::fs::remove_file(db_path);
    let _ = std::fs::remove_dir_all(blob_root);
}

fn workflow_with_binding(binding: PackageBinding) -> WorkflowDefinition {
    WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "same-pack function".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: SemVer::new(1, 0, 0),
        enabled: true,
        input_type: RuninatorType::Any,
        definition: WorkflowGraph::from_value(json!({
            "start": "start",
            "nodes": [
                { "id": "start", "kind": "start", "transitions": { "next": { "$node": "call" } } },
                {
                    "id": "call",
                    "kind": "action",
                    "action": {
                        "provider": "packages",
                        "function": "invoke",
                        "package_binding": binding
                    },
                    "transitions": { "next": { "$node": "end" } }
                },
                { "id": "end", "kind": "end" }
            ]
        }))
        .unwrap(),
        created_at: None,
        updated_at: None,
    }
}

#[tokio::test]
async fn resolves_a_same_pack_package_binding_to_the_published_uuid_tuple() {
    let (db, db_path) = test_db().await;
    let blob_root = std::env::temp_dir().join(format!("runinator-pack-blobs-{}", Uuid::now_v7()));
    let blobs = FsBlobStore::open(&blob_root).await.unwrap();
    blobs.create_bucket(PACKAGE_ARTIFACT_BUCKET).await.unwrap();
    let broker = Arc::new(InMemoryBroker::new());
    let service = PackOperations::new(db.clone(), Arc::new(blobs), UiEventPublisher::new(broker));

    let bytes = b"same-pack function archive".to_vec();
    let digest = digest_from_hex(&sha256_hex(&bytes));
    service
        .put_package_artifact_if_absent(&digest, bytes)
        .await
        .unwrap();
    let published = service
        .publish_package(&NewPackageVersion {
            package: NewPackage {
                name: "pdf".into(),
                namespace: Some("acme.shared".into()),
                description: None,
                org_id: None,
            },
            artifact_digest: digest.clone(),
            manifest: runinator_models::json!({"name":"pdf","namespace":"acme.shared","runtime":{"runtime":"python3.13"},"exports":[{"name":"render","handler":"render"}]}),
            runtime: PackageRuntimeSpec::new("python3.13"),
            exports: vec![NewPackageExport {
                implementation: Default::default(),
                name: "render".into(),
                handler: "render".into(),
                description: None,
                input: Vec::new(),
                output: Vec::new(),
                limits: Default::default(),
            }],
            alias: Some("latest".into()),
        })
        .await
        .unwrap();
    let actual = db
        .fetch_package_catalog()
        .await
        .unwrap()
        .into_iter()
        .find(|entry| entry.version_id == published.id && entry.export_name == "render")
        .expect("published export in catalog")
        .binding();
    let provisional = PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::now_v7(),
        package_name: "pdf".into(),
        namespace: Some("acme.shared".into()),
        version_id: Uuid::now_v7(),
        version: PROVISIONAL_PACKAGE_VERSION,
        export_id: Uuid::now_v7(),
        export_name: "render".into(),
        artifact_digest: digest,
        authoring_provider: None,
    };
    let mut bundle = WorkflowBundle {
        workflows: vec![workflow_with_binding(provisional)],
        triggers: Vec::new(),
    };

    service
        .resolve_provisional_package_bindings(&mut bundle, &[published])
        .await
        .unwrap();

    let binding = bundle.workflows[0].definition.nodes[1]
        .action
        .as_ref()
        .and_then(|action| action.package_binding.as_ref())
        .expect("resolved function binding");
    assert_eq!(binding, &actual);
    assert!(!binding.is_provisional());

    let package_id = actual.package_id;
    let moved = crate::repository::packages::move_package(
        db.as_ref(),
        package_id,
        Some("acme.documents".into()),
        "pdf-tools".into(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(moved.id, package_id);
    assert_eq!(moved.qualified_name(), "acme.documents.pdf-tools");
    assert!(
        db.fetch_catalog_item(crate::repository::provider_catalog_uri(
            "packages.acme.shared.pdf"
        ))
        .await
        .unwrap()
        .is_none()
    );
    assert!(
        db.fetch_catalog_item(crate::repository::provider_catalog_uri(
            "packages.acme.documents.pdf-tools"
        ))
        .await
        .unwrap()
        .is_some()
    );
    // The already-compiled call is an exact version/export UUID tuple and does not change.
    assert_eq!(binding, &actual);

    let _ = std::fs::remove_file(db_path);
    let _ = std::fs::remove_dir_all(blob_root);
}

#[tokio::test]
async fn profile_declared_and_consumed_in_one_pack_binds_to_server_uuid() {
    let (db, db_path) = test_db().await;
    let blob_root = std::env::temp_dir().join(format!("runinator-pack-blobs-{}", Uuid::now_v7()));
    let blobs = FsBlobStore::open(&blob_root).await.unwrap();
    let cipher = runinator_secrets::secret_cipher::SecretCipher::new("pack-instance");
    let service = PackOperations::new(
        db.clone(),
        Arc::new(blobs),
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
    )
    .with_cipher(cipher.clone());
    let org_id = Uuid::new_v4();
    let importing_user = Uuid::new_v4();
    db.upsert_catalog_item(crate::repository::provider_catalog_item(
        &ProviderMetadata {
            name: "github".into(),
            actions: vec![ActionMetadata::new("status", "status")],
            metadata: ProviderRuntimeMetadata {
                credential_scopes: vec!["github".into()],
                execution_profile: ExecutionProfileSupport::Subprocess,
                ..Default::default()
            },
        },
    ))
    .await
    .unwrap();
    let settings = SettingsBundle {
        settings: vec![SettingBundleEntry {
            scope: "acme.auth".into(),
            name: "api_token".into(),
            value: Value::String("secret".into()),
            schema: None,
            kind: SettingKind::Secret,
            updated_at: None,
            expires_at: None,
        }],
        execution_profiles: vec![ExecutionProfileBundleEntry {
            configuration: ExecutionProfilePutRequest {
                name: "github-default".into(),
                description: "GitHub login".into(),
                credential_scopes: vec!["github".into()],
                collection: ExecutionProfileCollectionSpec {
                    sources: vec![ExecutionProfileSource::File {
                        path: "~/.gitconfig".into(),
                        target: ".gitconfig".into(),
                    }],
                    ..Default::default()
                },
                exposure: ExecutionProfileExposureSpec::default(),
                enabled: true,
            },
            updated_at: None,
        }],
        ..Default::default()
    };
    let workflow = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "same-pack profile".into(),
        key: Some("same-pack-profile".into()),
        namespace: Some("acme.auth".into()),
        org_id: Some(org_id),
        version: SemVer::new(1, 0, 0),
        enabled: true,
        input_type: RuninatorType::Any,
        definition: WorkflowGraph::from_value(json!({
            "start": "start",
            "nodes": [
                { "id": "start", "kind": "start", "transitions": { "next": { "$node": "call" } } },
                {
                    "id": "call",
                    "kind": "action",
                    "action": {
                        "provider": "github",
                        "function": "status",
                        "execution_profile": ExecutionProfileBinding::unresolved("github-default")
                    },
                    "transitions": { "next": { "$node": "end" } }
                },
                { "id": "end", "kind": "end" }
            ]
        }))
        .unwrap(),
        created_at: None,
        updated_at: None,
    };

    let result = service
        .import_compiled_pack(PackImportRequest {
            contract_override_reason: None,
            workflows: WorkflowBundle {
                workflows: vec![workflow],
                triggers: Vec::new(),
            },
            settings: Some(&settings),
            pipelines: None,
            packages: &[],
            artifacts: &[],
            import_org: Some(org_id),
            owner: runinator_models::rbac::ScopeRef::new(
                runinator_models::rbac::ScopeKind::User,
                Some(importing_user),
            )
            .unwrap(),
            created_by: Some(importing_user),
            overwrite: true,
        })
        .await
        .expect("same-pack profile import");

    let setting = db
        .fetch_setting(
            Some(org_id),
            SettingKind::Secret,
            "acme.auth".into(),
            "api_token".into(),
        )
        .await
        .unwrap()
        .unwrap();
    assert!(cipher.try_decrypt(&setting.value).is_some());
    assert!(
        runinator_secrets::secret_cipher::SecretCipher::new("other-pack-instance")
            .try_decrypt(&setting.value)
            .is_none()
    );
    let profile_id = result.execution_profiles[0].id;
    let result_json = serde_json::to_value(&result).unwrap();
    let imported_profile = &result_json["execution_profiles"][0];
    assert!(imported_profile.get("current_revision").is_none());
    assert!(imported_profile.get("current_digest").is_none());
    let stored = db.fetch_workflows().await.unwrap();
    let binding = stored[0].definition.nodes[1]
        .action
        .as_ref()
        .and_then(|action| action.execution_profile.as_ref())
        .expect("bound profile");
    assert_eq!(binding.id(), profile_id);
    let profile_owner = db
        .fetch_resource_ownership(ResourceType::ExecutionProfile, profile_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(profile_owner.owner.id, Some(importing_user));
    let setting_id = db
        .fetch_setting(
            Some(org_id),
            SettingKind::Secret,
            "acme.auth".into(),
            "api_token".into(),
        )
        .await
        .unwrap()
        .unwrap()
        .id;
    let setting_owner = db
        .fetch_resource_ownership(ResourceType::Setting, setting_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(setting_owner.owner.id, Some(importing_user));
    let workflow_owner = db
        .fetch_resource_ownership(ResourceType::Workflow, stored[0].id.unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(workflow_owner.owner.id, Some(importing_user));

    let _ = std::fs::remove_file(db_path);
    let _ = std::fs::remove_dir_all(blob_root);
}
