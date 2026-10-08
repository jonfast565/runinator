use super::*;
use crate::services::{SettingConfiguration, SettingOperations};
use runinator_models::{
    artifacts::{ArtifactKind, ArtifactPath, ArtifactRef},
    json,
    settings::{SettingBinding, SettingKind},
    types::RuninatorType,
    workflows::{WorkflowGraph, WorkflowTriggerKind},
};
use runinator_secrets::secret_cipher::SecretCipher;
use runinator_store::{
    DatabaseImpl,
    roles::{DefinitionStore, WorkflowVmStore},
};
use std::sync::Arc;

#[tokio::test]
async fn cron_and_backfill_freeze_only_admitted_config_with_the_supplied_cipher() {
    let path = std::env::temp_dir().join(format!("runinator-trigger-config-{}.db", Uuid::now_v7()));
    let db = Arc::new(
        runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
            .await
            .unwrap(),
    );
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let cipher = SecretCipher::new("scheduler-instance");
    let settings = SettingOperations::new(db.clone()).with_cipher(cipher.clone());
    let setting = settings
        .configure(SettingConfiguration {
            org_id: None,
            kind: SettingKind::Config,
            scope: "scheduled".into(),
            name: "label".into(),
            value: "first".into(),
            schema: None,
            expires_at: None,
        })
        .await
        .unwrap();
    settings
        .configure(SettingConfiguration {
            org_id: None,
            kind: SettingKind::Config,
            scope: "private".into(),
            name: "unadmitted".into(),
            value: "hidden".into(),
            schema: None,
            expires_at: None,
        })
        .await
        .unwrap();
    let binding = SettingBinding {
        kind: SettingKind::Config,
        reference: ArtifactRef::current(
            ArtifactKind::Setting,
            setting.id,
            Some(ArtifactPath::new(Some("scheduled".into()), "label")),
        ),
    };
    let workflow = db.upsert_workflow(&WorkflowDefinition {
        output_type: Default::default(), id: None, name: "scheduled config".into(),
        key: Some("scheduled_config".into()), namespace: Some("runinator.tests".into()),
        org_id: None, version: runinator_models::semver::SemVer::new(1, 0, 0), enabled: true,
        input_type: RuninatorType::Any,
        definition: WorkflowGraph::from_value(json!({
            "start": "start", "metadata": { "artifact_refs": { "settings": [binding] } },
            "nodes": [
                { "id": "start", "kind": "start", "transitions": { "next": { "$node": "end" } } },
                { "id": "end", "kind": "end" }
            ]
        })).unwrap(), created_at: None, updated_at: None,
    }).await.unwrap();
    let now = Utc::now();
    let trigger = db
        .upsert_workflow_trigger(&WorkflowTrigger {
            id: None,
            workflow_id: workflow.id.unwrap(),
            kind: WorkflowTriggerKind::Cron,
            enabled: true,
            configuration: json!({ "cron": "* * * * *", "catchup": { "policy": "fire_once" } }),
            next_execution: Some(now - chrono::Duration::minutes(1)),
            blackout_start: None,
            blackout_end: None,
            metadata: Value::Null,
            created_at: None,
            updated_at: None,
        })
        .await
        .unwrap();
    let batch = claim_due_workflow_trigger_firings_with_cipher(
        &cipher,
        db.as_ref(),
        "scheduler".into(),
        10,
    )
    .await
    .unwrap();
    assert_eq!(batch.runs.len(), 1);
    let scheduled_id = batch.runs[0].id;
    let first_config = json!({ "scheduled": { "label": "first" } });
    assert_eq!(
        db.fetch_workflow_continuations(scheduled_id).await.unwrap()[0]
            .locals
            .get("config"),
        Some(&first_config)
    );
    settings
        .configure(SettingConfiguration {
            org_id: None,
            kind: SettingKind::Config,
            scope: "scheduled".into(),
            name: "label".into(),
            value: "second".into(),
            schema: None,
            expires_at: None,
        })
        .await
        .unwrap();
    let (_, runs) = backfill_workflow_trigger_with_cipher(
        &cipher,
        db.as_ref(),
        trigger.id.unwrap(),
        &BackfillRequest {
            from: now - chrono::Duration::minutes(10),
            to: now - chrono::Duration::minutes(8),
            limit: Some(1),
            dry_run: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        db.fetch_workflow_continuations(runs[0].id).await.unwrap()[0]
            .locals
            .get("config"),
        Some(&json!({ "scheduled": { "label": "second" } }))
    );
    assert_eq!(
        db.fetch_workflow_continuations(scheduled_id).await.unwrap()[0]
            .locals
            .get("config"),
        Some(&first_config)
    );
    drop(settings);
    drop(db);
    let _ = std::fs::remove_file(path);
}
