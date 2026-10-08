use std::{path::PathBuf, sync::Arc};

use runinator_broker_core::{UiEventPublisher, in_memory::InMemoryBroker};
use runinator_database::sqlite::SqliteDb;
use runinator_models::{
    bundles::{SettingBundleEntry, SettingsBundle},
    json,
    orchestration::{IngressAction, IngressLifecycle, IngressPolicy},
    pipelines::{
        PIPELINE_GRAPH_VERSION, Pipeline, PipelineBundle, PipelineDefaults, PipelineGraph,
        PipelineMember, PipelineSpec, PipelineTriggerSpec,
    },
    schedules::WorkflowConcurrency,
    semver::SemVer,
    settings::SettingKind,
    types::RuninatorType,
    value::Value,
    workflows::{WorkflowDefinition, WorkflowGraph, WorkflowTriggerKind},
};
use runinator_store::{
    DatabaseImpl, EngineStore,
    roles::{DefinitionStore, ScheduleStore},
};

use super::*;

async fn test_db() -> (Arc<SqliteDb>, PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "runinator-pipeline-operations-{}.db",
        uuid::Uuid::new_v4()
    ));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    (Arc::new(db), path)
}

fn member_workflow() -> WorkflowDefinition {
    WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "pipeline member".into(),
        key: Some("pipeline_member".into()),
        namespace: Some("runinator.tests".into()),
        org_id: None,
        version: SemVer::new(1, 0, 0),
        enabled: true,
        input_type: RuninatorType::Any,
        definition: WorkflowGraph::from_value(json!({
            "start": "start",
            "nodes": [
                { "id": "start", "kind": "start", "transitions": { "next": { "$node": "end" } } },
                { "id": "end", "kind": "end" }
            ]
        }))
        .unwrap(),
        created_at: None,
        updated_at: None,
    }
}

fn pipeline() -> Pipeline {
    Pipeline {
        id: None,
        name: "service boundary".into(),
        key: Some("service_boundary".into()),
        namespace: Some("runinator.tests".into()),
        description: None,
        org_id: None,
        enabled: true,
        graph: PipelineGraph {
            version: PIPELINE_GRAPH_VERSION,
            ..Default::default()
        },
        concurrency: WorkflowConcurrency::default(),
        defaults: PipelineDefaults::default(),
        metadata: Value::default(),
        created_at: None,
        updated_at: None,
    }
}

#[tokio::test]
async fn pack_pipeline_import_binds_and_live_resolves_admission_label() {
    let (db, path) = test_db().await;
    let workflow = db.upsert_workflow(&member_workflow()).await.unwrap();
    let cipher = runinator_secrets::secret_cipher::SecretCipher::new("pipeline-ingress-instance");
    let settings = crate::services::SettingOperations::new(db.clone()).with_cipher(cipher.clone());
    let bundle = SettingsBundle {
        version: 1,
        settings: vec![SettingBundleEntry {
            scope: "sdlc".into(),
            name: "admission_label".into(),
            value: Value::String("autodev".into()),
            schema: Some(json!({ "type": "string" })),
            kind: SettingKind::Config,
            updated_at: None,
            expires_at: None,
        }],
        execution_profiles: Vec::new(),
    };
    settings.import(None, &bundle, true).await.unwrap();
    let setting = db
        .fetch_setting(
            None,
            SettingKind::Config,
            "sdlc".into(),
            "admission_label".into(),
        )
        .await
        .unwrap()
        .expect("imported admission label");
    let pipeline_bundle = runinator_rexrap::parse_pipeline_str(
        r#"
pipeline "SDLC" {
    key sdlc
    namespace runinator.tests
    ingress scope "mission.sdlc" {
        on "issue_updated" when unbound
            if "/issue/fields/labels" contains config.sdlc.admission_label
            -> start
        on "issue_updated" when active
            if "/issue/fields/labels" contains config.sdlc.admission_label
            -> record
    }
    workflow "runinator.tests.pipeline_member"
}
"#,
    )
    .unwrap();
    let saved = crate::repository::import_pipeline_bundle_with(db.as_ref(), &pipeline_bundle, None)
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(saved.graph.members[0].workflow_id, workflow.id.unwrap());
    let policy: IngressPolicy =
        serde_json::from_value(saved.metadata.get("ingress").unwrap().clone().into()).unwrap();
    assert_eq!(policy.setting_bindings.len(), 1);
    assert_eq!(policy.setting_bindings[0].reference.id, setting.id);

    let event = json!({ "issue": { "fields": { "labels": ["autodev"] } } });
    let resolved = crate::repository::resolve_ingress_policy_settings_with_cipher(
        &cipher,
        db.as_ref(),
        None,
        &policy,
    )
    .await
    .unwrap();
    assert_eq!(
        resolved.action_for_payload("issue_updated", IngressLifecycle::Unbound, &event),
        Some(IngressAction::Start)
    );
    assert_eq!(
        serde_json::to_value(&resolved).unwrap()["routes"][0]["predicates"][0]["value"],
        serde_json::json!({ "$ref": { "config": ["sdlc", "admission_label"] } })
    );

    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(
        db.clone(),
        broker.clone(),
        UiEventPublisher::new(broker),
        None,
    )
    .with_cipher(cipher.clone());
    let pipeline_id = saved.id.unwrap();
    let started = service
        .process_ingress(
            pipeline_id,
            None,
            crate::services::PipelineIngressRequest {
                source: "jira".into(),
                event_id: "updated-1".into(),
                event_type: "issue_updated".into(),
                correlation_key: "EXAMPLE-42".into(),
                payload: event.clone(),
                provenance: Value::Null,
                occurred_at: None,
            },
            None,
        )
        .await
        .expect("matching Jira label starts a generation");
    assert_eq!(started.disposition, "started");

    let moved = settings
        .move_setting(
            setting.id,
            None,
            SettingKind::Config,
            "sdlc_live".into(),
            "admission_label".into(),
        )
        .await
        .unwrap()
        .expect("the UUID-bound setting moves");
    assert_eq!(moved.id, setting.id);

    settings
        .configure(crate::services::SettingConfiguration {
            org_id: None,
            kind: SettingKind::Config,
            scope: "sdlc_live".into(),
            name: "admission_label".into(),
            value: Value::String("manual".into()),
            schema: None,
            expires_at: None,
        })
        .await
        .unwrap();
    let snapshot: IngressPolicy =
        serde_json::from_value(serde_json::to_value(&resolved).unwrap()).unwrap();
    let resolved = crate::repository::resolve_ingress_policy_settings_with_cipher(
        &cipher,
        db.as_ref(),
        None,
        &snapshot,
    )
    .await
    .unwrap();
    assert_eq!(
        resolved.action_for_payload("issue_updated", IngressLifecycle::Unbound, &event),
        None
    );
    assert_eq!(
        resolved.action_for_payload(
            "issue_updated",
            IngressLifecycle::Unbound,
            &json!({ "issue": { "fields": { "labels": ["manual"] } } }),
        ),
        Some(IngressAction::Start)
    );
    let rejected = service
        .process_ingress(
            pipeline_id,
            None,
            crate::services::PipelineIngressRequest {
                source: "jira".into(),
                event_id: "updated-2".into(),
                event_type: "issue_updated".into(),
                correlation_key: "EXAMPLE-42".into(),
                payload: event,
                provenance: Value::Null,
                occurred_at: None,
            },
            None,
        )
        .await
        .expect_err("an active mission rejects a Jira update with the old label");
    assert!(matches!(
        rejected,
        crate::services::PipelineIngressError::Conflict(_)
    ));
    let recorded = service
        .process_approved_ingress(
            pipeline_id,
            None,
            crate::services::PipelineIngressRequest {
                source: "jira".into(),
                event_id: "updated-3".into(),
                event_type: "issue_updated".into(),
                correlation_key: "EXAMPLE-42".into(),
                payload: json!({ "issue": { "fields": { "labels": ["manual"] } } }),
                provenance: Value::Null,
                occurred_at: None,
            },
            None,
        )
        .await
        .expect("an active mission records a Jira update with the new label");
    assert_eq!(recorded.disposition, "recorded");
    assert!(
        !settings
            .delete(
                None,
                SettingKind::Config,
                "sdlc_live".into(),
                "admission_label".into(),
            )
            .await
            .unwrap()
            .is_empty(),
        "the pipeline binding prevents deleting the live setting"
    );
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn save_persists_a_valid_pipeline_through_the_service() {
    let (db, path) = test_db().await;
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(
        db.clone(),
        broker.clone(),
        UiEventPublisher::new(broker),
        None,
    );

    let saved = service.save(&pipeline()).await.unwrap();
    let id = saved.id.expect("saved pipeline receives an id");
    assert_eq!(
        service.fetch(id).await.unwrap().unwrap().name,
        "service boundary"
    );
    let revisions = db.fetch_pipeline_revisions(id, 10).await.unwrap();
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].revision, 1);
    assert!(revisions[0].digest.starts_with("sha256:"));

    // Re-saving an identical head is idempotent; an executable edit creates the next snapshot.
    service.save(&saved).await.unwrap();
    assert_eq!(db.fetch_pipeline_revisions(id, 10).await.unwrap().len(), 1);
    let mut edited = saved;
    edited.metadata = runinator_models::json!({ "release": 2 });
    service.save(&edited).await.unwrap();
    let revisions = db.fetch_pipeline_revisions(id, 10).await.unwrap();
    assert_eq!(revisions.len(), 2);
    assert_eq!(revisions[0].revision, 2);
    assert_ne!(revisions[0].digest, revisions[1].digest);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn authored_pipeline_updates_cannot_replace_system_metadata() {
    let (db, path) = test_db().await;
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(db, broker.clone(), UiEventPublisher::new(broker), None);
    let mut initial = pipeline();
    initial.metadata = json!({
        "managed_by": "rexrap",
        "requires_reimport": false,
        "release": 1,
    });
    let saved = service.save(&initial).await.unwrap();
    let id = saved.id.unwrap();
    let mut authored = saved;
    authored.metadata = json!({
        "managed_by": "functions",
        "requires_reimport": true,
        "release": 2,
    });

    let updated = service.update(id, authored).await.unwrap().unwrap();
    assert_eq!(
        updated.metadata.get("managed_by"),
        Some(&Value::from("rexrap"))
    );
    assert_eq!(
        updated.metadata.get("requires_reimport"),
        Some(&Value::Bool(false))
    );
    assert_eq!(updated.metadata.get("release"), Some(&Value::from(2)));
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn disabled_pipeline_rejects_new_manual_runs() {
    let (db, path) = test_db().await;
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(db, broker.clone(), UiEventPublisher::new(broker), None);
    let saved = service.save(&pipeline()).await.unwrap();
    let id = saved.id.unwrap();

    let disabled = service.set_enabled(id, false).await.unwrap().unwrap();
    assert!(!disabled.enabled);
    let error = service
        .create_run(
            id,
            Value::Object(Default::default()),
            None,
            Some("test".into()),
            None,
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("Pipeline is disabled"));

    let enabled = service.set_enabled(id, true).await.unwrap().unwrap();
    assert!(enabled.enabled);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn save_requires_pipeline_identity_and_canonical_member_keys() {
    let (db, path) = test_db().await;
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(db, broker.clone(), UiEventPublisher::new(broker), None);

    let mut missing_namespace = pipeline();
    missing_namespace.namespace = None;
    let error = service.save(&missing_namespace).await.unwrap_err();
    assert!(error.to_string().contains("namespace is required"));

    let mut missing_key = pipeline();
    missing_key.key = None;
    let error = service.save(&missing_key).await.unwrap_err();
    assert!(error.to_string().contains("key is required"));

    service.save(&pipeline()).await.unwrap();
    let error = service.save(&pipeline()).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("stable key 'service_boundary' is already in use")
    );

    let mut bare_member = pipeline();
    bare_member.key = Some("bare_member".into());
    bare_member.graph.members.push(PipelineMember {
        workspace: None,
        key: "display name".into(),
        workflow_id: uuid::Uuid::now_v7(),
        failure_mode: Default::default(),
    });
    let error = service.save(&bare_member).await.unwrap_err();
    assert!(error.to_string().contains("canonical namespace.key"));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn save_validates_ingress_and_orchestration_as_one_pipeline_contract() {
    let (db, path) = test_db().await;
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(db, broker.clone(), UiEventPublisher::new(broker), None);

    let mut unmanaged_dispatch = pipeline();
    unmanaged_dispatch.metadata = json!({
        "ingress": {
            "scope": "items",
            "routes": [{
                "event_type": "updated",
                "lifecycle": "active",
                "action": "dispatch",
                "intent": "refresh"
            }]
        }
    });
    let error = service.save(&unmanaged_dispatch).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("requires an orchestration policy")
    );

    let mut missing_ingress = pipeline();
    missing_ingress.metadata = json!({
        "orchestration": {
            "intents": {
                "refresh": { "effect": "observe", "priority": 10 }
            }
        }
    });
    let error = service.save(&missing_ingress).await.unwrap_err();
    assert!(error.to_string().contains("requires an ingress policy"));

    let mut unknown_intent = pipeline();
    unknown_intent.metadata = json!({
        "ingress": {
            "scope": "items",
            "routes": [{
                "event_type": "created",
                "lifecycle": "unbound",
                "action": "start"
            }, {
                "event_type": "updated",
                "lifecycle": "active",
                "action": "dispatch",
                "intent": "missing"
            }]
        },
        "orchestration": {
            "intents": {
                "refresh": { "effect": "observe", "priority": 10 }
            }
        }
    });
    let error = service.save(&unknown_intent).await.unwrap_err();
    assert!(error.to_string().contains("does not exist"));

    if let Some(intent) = unknown_intent
        .metadata
        .pointer_mut("/ingress/routes/1/intent")
    {
        *intent = Value::String("refresh".into());
    }
    service
        .save(&unknown_intent)
        .await
        .expect("matching ingress and orchestration policies save together");

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn import_uses_canonical_members_and_resolves_same_pack_pipeline_sources() {
    let (db, path) = test_db().await;
    let mut alpha = member_workflow();
    alpha.name = "Build".into();
    alpha.key = Some("build".into());
    alpha.namespace = Some("acme.alpha".into());
    db.upsert_workflow(&alpha).await.unwrap();

    let mut beta = member_workflow();
    beta.name = "Build".into();
    beta.key = Some("build".into());
    beta.namespace = Some("acme.beta".into());
    let beta = db.upsert_workflow(&beta).await.unwrap();
    let beta_id = beta.id.unwrap();

    let source = PipelineSpec {
        name: "Source".into(),
        key: Some("source".into()),
        namespace: Some("acme.pipelines".into()),
        description: None,
        defaults: Default::default(),
        members: vec!["acme.beta.build".into()],
        links: Vec::new(),
        joins: Vec::new(),
        concurrency: Default::default(),
        metadata: runinator_models::json!({
            "ingress": {
                "scope": "acme.release",
                "routes": [{
                    "event_type": "created",
                    "lifecycle": "unbound",
                    "action": "start"
                }]
            }
        }),
        triggers: Vec::new(),
    };
    let target = PipelineSpec {
        name: "Target".into(),
        key: Some("target".into()),
        namespace: Some("acme.pipelines".into()),
        description: None,
        defaults: Default::default(),
        members: vec!["acme.beta.build".into()],
        links: Vec::new(),
        joins: Vec::new(),
        concurrency: Default::default(),
        metadata: runinator_models::json!({}),
        triggers: vec![
            PipelineTriggerSpec {
                kind: WorkflowTriggerKind::Chained,
                enabled: true,
                configuration: json!({
                    "on": "success",
                    "source_pipeline": "acme.pipelines.source",
                    "parameters": {},
                }),
            },
            PipelineTriggerSpec {
                kind: WorkflowTriggerKind::Chained,
                enabled: true,
                configuration: json!({
                    "on": "complete",
                    "source_workflow": "acme.beta.build",
                    "parameters": {},
                }),
            },
        ],
    };

    let imported = crate::repository::import_pipeline_bundle_with(
        db.as_ref(),
        &PipelineBundle {
            pipelines: vec![source, target],
        },
        None,
    )
    .await
    .unwrap();
    let source_id = imported[0].id.unwrap();
    let target_id = imported[1].id.unwrap();
    assert_eq!(imported[1].graph.members[0].workflow_id, beta_id);
    assert_eq!(
        imported[0]
            .metadata
            .get("ingress")
            .and_then(|value| value.get("scope"))
            .and_then(Value::as_str),
        Some("acme.release")
    );
    assert_eq!(
        imported[0]
            .metadata
            .get("managed_by")
            .and_then(Value::as_str),
        Some("rexrap")
    );

    let triggers = db.fetch_pipeline_triggers(target_id).await.unwrap();
    assert_eq!(triggers.len(), 2);
    let pipeline_trigger = triggers
        .iter()
        .find(|trigger| trigger.configuration.get("source_pipeline").is_some())
        .unwrap();
    assert_eq!(
        pipeline_trigger
            .configuration
            .get("source_pipeline")
            .and_then(Value::as_str),
        Some("acme.pipelines.source")
    );
    assert_eq!(
        pipeline_trigger
            .configuration
            .get("source_pipeline_id")
            .and_then(Value::as_str),
        Some(source_id.to_string().as_str())
    );
    let workflow_trigger = triggers
        .iter()
        .find(|trigger| trigger.configuration.get("source_workflow").is_some())
        .unwrap();
    assert_eq!(
        workflow_trigger
            .configuration
            .get("source_workflow_id")
            .and_then(Value::as_str),
        Some(beta_id.to_string().as_str())
    );

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_pinned_pipeline_start_snapshots_the_requested_revision() {
    let (db, path) = test_db().await;
    let workflow = db.upsert_workflow(&member_workflow()).await.unwrap();
    let workflow_id = workflow.id.unwrap();
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(db, broker.clone(), UiEventPublisher::new(broker), None);
    let mut first = pipeline();
    first.graph.members.push(PipelineMember {
        workspace: None,
        key: "runinator.tests.pipeline_member".into(),
        workflow_id,
        failure_mode: Default::default(),
    });
    first.metadata = json!({ "release": 1 });
    let first = service.save(&first).await.unwrap();
    let pipeline_id = first.id.unwrap();
    let mut second = first;
    second.metadata = json!({ "release": 2 });
    service.save(&second).await.unwrap();

    let run = service
        .create_run(
            pipeline_id,
            Value::Object(Default::default()),
            Some(1),
            Some("test".into()),
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        run.pipeline_snapshot
            .as_ref()
            .and_then(|pipeline| pipeline.metadata.get("release"))
            .and_then(Value::as_i64),
        Some(1)
    );

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn rexrap_source_replaces_every_portable_pipeline_field() {
    let (db, path) = test_db().await;
    let workflow = db.upsert_workflow(&member_workflow()).await.unwrap();
    let broker = Arc::new(InMemoryBroker::new());
    let service = PipelineOperations::new(
        db.clone(),
        broker.clone(),
        UiEventPublisher::new(broker),
        None,
    );
    let mut initial = pipeline();
    initial.metadata = json!({ "release": 1 });
    initial.defaults.links_enabled_by_default = false;
    initial.defaults.default_parameters = json!({ "release": "stable" });
    initial.defaults.default_failure_mode =
        runinator_models::pipelines::PipelineMemberFailureMode::Inquire;
    let initial = service.save(&initial).await.unwrap();
    let pipeline_id = initial.id.unwrap();
    let source = r#"
pipeline "updated surface" {
    key service_boundary
    namespace runinator.tests
    links_enabled_by_default false
    default_parameters { release: "stable" }
    default_failure_mode inquire
    metadata { release: 2 }

    ingress scope "correlations" {
        on "created" when unbound
            -> start
    }

    workflow "runinator.tests.pipeline_member" on_failure continue
}
"#;

    let saved = service
        .update_from_rexrap(pipeline_id, source)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.id, Some(pipeline_id));
    assert_eq!(saved.name, "updated surface");
    assert_eq!(saved.graph.members[0].workflow_id, workflow.id.unwrap());
    assert!(!saved.defaults.links_enabled_by_default);
    assert_eq!(
        saved.defaults.default_parameters.get("release"),
        Some(&Value::from("stable"))
    );
    assert_eq!(
        saved.defaults.default_failure_mode,
        runinator_models::pipelines::PipelineMemberFailureMode::Inquire
    );
    assert_eq!(
        saved.metadata.get("release").and_then(Value::as_i64),
        Some(2)
    );
    assert_eq!(
        saved
            .metadata
            .pointer("/ingress/scope")
            .and_then(Value::as_str),
        Some("correlations")
    );

    let rendered = service.rexrap_source(pipeline_id).await.unwrap().unwrap();
    assert!(rendered.contains("pipeline \"updated surface\""));
    assert!(rendered.contains("ingress scope \"correlations\""));
    assert!(rendered.contains("links_enabled_by_default false"));
    assert!(rendered.contains("default_failure_mode inquire"));
    assert!(rendered.contains("release: 2"));
    let _ = std::fs::remove_file(path);
}
