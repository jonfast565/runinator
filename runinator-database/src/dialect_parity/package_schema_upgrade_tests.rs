//! Upgrade fixtures use the shipped baseline, not a hand-maintained approximation of it.

use super::*;
use crate::backend::{SqlBackend, SqlStore};
use runinator_store::prelude::*;
use sqlx::{
    AssertSqlSafe, ColumnIndex, Database, Decode, Encode, Executor, IntoArguments, Row, Type,
};

pub(crate) async fn upgrade<B>(db: &SqlStore<B>)
where
    B: SqlBackend,
    SqlStore<B>: DatabaseImpl + WorkflowVmStore,
    for<'q> i64: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> &'q str: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> String: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Uuid: Encode<'q, B::Db> + Type<B::Db>,
    for<'r> i64: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> String: Decode<'r, B::Db> + Type<B::Db>,
    for<'c> &'c str: ColumnIndex<<B::Db as Database>::Row>,
    usize: ColumnIndex<<B::Db as Database>::Row>,
    <B::Db as Database>::Arguments: IntoArguments<B::Db>,
    for<'c> &'c mut <B::Db as Database>::Connection: Executor<'c, Database = B::Db>,
{
    let package_id = Uuid::now_v7();
    let version_id = Uuid::now_v7();
    let export_id = Uuid::now_v7();
    let alias_id = Uuid::now_v7();
    let grant_id = Uuid::now_v7();
    let principal_id = Uuid::now_v7();
    let adapter_id = Uuid::now_v7();
    let digest = format!("sha256:{}", "f".repeat(64));
    let sql = |template: &str| AssertSqlSafe(db.dialect().render(template));
    let runtime =
        serde_json::json!({"runtime":"python3.13","setup_script":"pip install fixed-dependency"});
    let manifest = serde_json::json!({"package":{"name":"old-package"},"runtime":runtime});
    sqlx::query(sql("INSERT INTO function_artifacts (digest, size_bytes, uri, media_type, created_at) VALUES (?, 4, 'blob://original/immutable.zip', 'application/zip', 1)"))
        .bind(&digest).execute(db.pool()).await.unwrap();
    sqlx::query(sql("INSERT INTO function_packages (id, namespace, name, identity_key, latest_version, created_at, updated_at) VALUES (?, 'tests', 'old-package', ?, 7, 1, 1)"))
        .bind(package_id).bind("global\u{1f}tests\u{1f}old-package").execute(db.pool()).await.unwrap();
    sqlx::query(sql("INSERT INTO function_versions (id, package_id, version, artifact_digest, manifest, runtime, created_at) VALUES (?, ?, 7, ?, ?, ?, 1)"))
        .bind(version_id).bind(package_id).bind(&digest).bind(manifest.to_string()).bind(runtime.to_string()).execute(db.pool()).await.unwrap();
    sqlx::query(sql("INSERT INTO function_exports (id, version_id, name, handler, input, output, limits, created_at) VALUES (?, ?, 'run', 'actions.run', '[]', '[]', '{}', 1)"))
        .bind(export_id).bind(version_id).execute(db.pool()).await.unwrap();
    sqlx::query(sql("INSERT INTO function_aliases (id, package_id, name, version_id, created_at, updated_at) VALUES (?, ?, 'latest', ?, 1, 1)"))
        .bind(alias_id).bind(package_id).bind(version_id).execute(db.pool()).await.unwrap();
    sqlx::query(sql("INSERT INTO resource_ownership (resource_type, resource_id, tenant_scope_kind, owner_scope_kind, authz_version, created_at, updated_at) VALUES ('function_package', ?, 'platform', 'platform', 11, 1, 1)"))
        .bind(package_id).execute(db.pool()).await.unwrap();
    sqlx::query(sql("INSERT INTO resource_grants (id, resource_type, resource_id, principal_type, principal_id, permission, created_at) VALUES (?, 'function_package', ?, 'user', ?, 'owner', 1)"))
        .bind(grant_id).bind(package_id).bind(principal_id).execute(db.pool()).await.unwrap();

    let workflow = db
        .upsert_workflow(&sample_workflow("upgrade-function-fixture"))
        .await
        .unwrap();
    let binding = runinator_models::packages::PackageBinding {
        implementation: Default::default(),
        package_id,
        package_name: "old-package".into(),
        namespace: Some("tests".into()),
        version_id,
        version: 7,
        export_id,
        export_name: "run".into(),
        artifact_digest: digest.clone(),
        authoring_provider: None,
    };
    let graph = serde_json::json!({"nodes":[{"id":"old", "kind":"action", "action":{
        "provider":"functions", "function":"invoke", "configuration":{"input":{"function_binding":"user data"}},
        "function_binding":binding, "required_labels":{"runner":"functions"}
    }}]});
    sqlx::query(sql("UPDATE workflows SET definition = ? WHERE id = ?"))
        .bind(graph.to_string())
        .bind(workflow.id.unwrap())
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query(sql("INSERT INTO function_adapter_workflows (id, export_id, workflow_id, created_at) VALUES (?, ?, ?, 1)"))
        .bind(adapter_id).bind(export_id).bind(workflow.id.unwrap()).execute(db.pool()).await.unwrap();

    db.run_init_scripts(&[]).await.unwrap();
    assert!(
        db.fetch_package_version(version_id).await.is_err(),
        "legacy runtime must not be accepted by typed reads"
    );
    let invalid_version = Uuid::now_v7();
    sqlx::query(sql("INSERT INTO package_versions (id, package_id, version, artifact_digest, manifest, runtime, created_at) VALUES (?, ?, 8, ?, '[', ?, 1)"))
        .bind(invalid_version).bind(package_id).bind(&digest).bind(runtime.to_string()).execute(db.pool()).await.unwrap();
    assert!(
        db.prepare_package_cutover().await.is_err(),
        "invalid manifests must stop the explicit upgrade"
    );
    let unchanged: String =
        sqlx::query_scalar(sql("SELECT runtime FROM package_versions WHERE id = ?"))
            .bind(version_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&unchanged).unwrap(),
        runtime,
        "failed preparation must roll back runtime changes"
    );
    sqlx::query(sql("DELETE FROM package_versions WHERE id = ?"))
        .bind(invalid_version)
        .execute(db.pool())
        .await
        .unwrap();
    db.prepare_package_cutover().await.unwrap();
    db.prepare_package_cutover().await.unwrap();
    let prepared = db.fetch_package_version(version_id).await.unwrap().unwrap();
    assert_eq!(
        prepared.runtime.prepare,
        vec![vec!["sh", "-eu", "-c", "pip install fixed-dependency"]]
    );
    assert!(prepared.manifest["runtime"].get("setup_script").is_none());
    let completed: i64 =
        sqlx::query_scalar("SELECT completed FROM package_cutover_state WHERE id = 1")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(
        completed, 0,
        "runtime preparation must not complete native binding migration before baselines are installed"
    );
    let pending: String = sqlx::query_scalar(sql("SELECT definition FROM workflows WHERE id = ?"))
        .bind(workflow.id.unwrap())
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&pending).unwrap()["nodes"][0]["action"]["provider"],
        "functions"
    );
    db.complete_package_cutover(&[]).await.unwrap();
    let current_runtime: String =
        sqlx::query_scalar(sql("SELECT runtime FROM package_versions WHERE id = ?"))
            .bind(version_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    let mut retired_runtime: serde_json::Value = serde_json::from_str(&current_runtime).unwrap();
    retired_runtime["setup_script"] = serde_json::json!("retired format after cutover");
    sqlx::query(sql("UPDATE package_versions SET runtime = ? WHERE id = ?"))
        .bind(retired_runtime.to_string())
        .bind(version_id)
        .execute(db.pool())
        .await
        .unwrap();
    db.prepare_package_cutover().await.unwrap();
    db.complete_package_cutover(&[]).await.unwrap();
    assert!(
        db.fetch_package_version(version_id).await.is_err(),
        "completed cutover must not reaccept retired runtime fields"
    );
    let retained: String =
        sqlx::query_scalar(sql("SELECT runtime FROM package_versions WHERE id = ?"))
            .bind(version_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&retained).unwrap(),
        retired_runtime,
        "completed upgrade must not remediate newly introduced legacy fields"
    );
    sqlx::query(sql("UPDATE package_versions SET runtime = ? WHERE id = ?"))
        .bind(current_runtime)
        .bind(version_id)
        .execute(db.pool())
        .await
        .unwrap();
    for column in ["runtime", "manifest"] {
        let original: String = sqlx::query_scalar(sql(&format!(
            "SELECT {column} FROM package_versions WHERE id = ?"
        )))
        .bind(version_id)
        .fetch_one(db.pool())
        .await
        .unwrap();
        sqlx::query(sql(&format!(
            "UPDATE package_versions SET {column} = ? WHERE id = ?"
        )))
        .bind("[")
        .bind(version_id)
        .execute(db.pool())
        .await
        .unwrap();
        let error = db.fetch_package_version(version_id).await.unwrap_err();
        assert_eq!(
            error
                .downcast_ref::<runinator_platform::errors::RuntimeError>()
                .unwrap()
                .numbered_code(),
            Some("RUNI522")
        );
        sqlx::query(sql(&format!(
            "UPDATE package_versions SET {column} = ? WHERE id = ?"
        )))
        .bind(original)
        .bind(version_id)
        .execute(db.pool())
        .await
        .unwrap();
    }
    for column in ["input", "output", "limits"] {
        let original: String = sqlx::query_scalar(sql(&format!(
            "SELECT {column} FROM package_exports WHERE id = ?"
        )))
        .bind(export_id)
        .fetch_one(db.pool())
        .await
        .unwrap();
        sqlx::query(sql(&format!(
            "UPDATE package_exports SET {column} = ? WHERE id = ?"
        )))
        .bind("[")
        .bind(export_id)
        .execute(db.pool())
        .await
        .unwrap();
        let error = db.fetch_package_export(export_id).await.unwrap_err();
        assert_eq!(
            error
                .downcast_ref::<runinator_platform::errors::RuntimeError>()
                .unwrap()
                .numbered_code(),
            Some("RUNI522")
        );
        sqlx::query(sql(&format!(
            "UPDATE package_exports SET {column} = ? WHERE id = ?"
        )))
        .bind(original)
        .bind(export_id)
        .execute(db.pool())
        .await
        .unwrap();
    }
    let original: String =
        sqlx::query_scalar(sql("SELECT manifest FROM package_versions WHERE id = ?"))
            .bind(version_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    sqlx::query(sql("UPDATE package_versions SET manifest = ? WHERE id = ?"))
        .bind("{\"provider\":\"invalid contract\"}")
        .bind(version_id)
        .execute(db.pool())
        .await
        .unwrap();
    assert!(
        db.fetch_package_catalog().await.is_err(),
        "malformed declared authentication must not become a generic export"
    );
    sqlx::query(sql("UPDATE package_versions SET manifest = ? WHERE id = ?"))
        .bind(original)
        .bind(version_id)
        .execute(db.pool())
        .await
        .unwrap();
    let package = db.fetch_package_by_id(package_id).await.unwrap().unwrap();
    assert_eq!(package.latest_version, Some(7));
    let stored_version = db.fetch_package_version(version_id).await.unwrap().unwrap();
    assert_eq!(stored_version.artifact_digest, digest);
    assert_eq!(
        stored_version.runtime.prepare,
        vec![vec!["sh", "-eu", "-c", "pip install fixed-dependency"]]
    );
    assert!(
        stored_version.manifest["runtime"]
            .get("setup_script")
            .is_none()
    );
    assert_eq!(
        db.fetch_package_artifact(&digest)
            .await
            .unwrap()
            .unwrap()
            .uri,
        "blob://original/immutable.zip"
    );
    assert_eq!(
        db.fetch_package_alias(package_id, "latest")
            .await
            .unwrap()
            .unwrap()
            .id,
        alias_id
    );
    assert_eq!(
        db.fetch_package_adapter_workflow(export_id)
            .await
            .unwrap()
            .unwrap()
            .id,
        adapter_id
    );
    let workflow = db
        .fetch_workflow(workflow.id.unwrap())
        .await
        .unwrap()
        .unwrap();
    let action = workflow.definition.nodes[0].action.as_ref().unwrap();
    assert_eq!(action.package_binding.as_ref(), Some(&binding));
    assert_eq!(action.provider, "packages");
    assert_eq!(
        action.configuration.as_value()["input"]["function_binding"],
        Value::from("user data")
    );
    let owner = sqlx::query(sql(
        "SELECT resource_type, authz_version FROM resource_ownership WHERE resource_id = ?",
    ))
    .bind(package_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(owner.get::<String, _>("resource_type"), "code_package");
    assert_eq!(owner.get::<i64, _>("authz_version"), 11);
    let grant: String = sqlx::query_scalar(sql(
        "SELECT resource_type FROM resource_grants WHERE id = ?",
    ))
    .bind(grant_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(grant, "code_package");
    let old_owner = sqlx::query(sql("INSERT INTO resource_ownership (resource_type, resource_id, tenant_scope_kind, owner_scope_kind, authz_version, created_at, updated_at) VALUES ('function_package', ?, 'platform', 'platform', 11, 1, 1)"))
        .bind(Uuid::now_v7()).execute(db.pool()).await;
    assert!(
        old_owner.is_err(),
        "old resource kinds must be rejected after upgrade"
    );
    db.run_init_scripts(&[]).await.unwrap();
    db.complete_package_cutover(&[]).await.unwrap();
}
