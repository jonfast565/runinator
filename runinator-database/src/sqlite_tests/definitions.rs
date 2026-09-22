//! workflow and pipeline definition rows: upsert by name, namespaced resolution, siblings sharing a
//! name, and pipeline create/update/delete.

use super::*;

#[tokio::test]
async fn upsert_workflow_without_id_updates_existing_name() {
    let path = std::env::temp_dir().join(format!(
        "runinator-workflow-upsert-{}.db",
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let first = db.upsert_workflow(&workflow("pipeline")).await.unwrap();
    let mut updated = workflow("pipeline");
    updated.version = runinator_models::semver::SemVer::new(2, 0, 0);
    updated.definition = WorkflowGraph::from_value(
        runinator_models::json!({ "nodes": [{ "id": "done", "kind": "end" }] }),
    )
    .unwrap();

    let second = db.upsert_workflow(&updated).await.unwrap();
    let workflows = db.fetch_workflows().await.unwrap();

    assert_eq!(second.id, first.id);
    assert_eq!(
        second.version,
        runinator_models::semver::SemVer::new(2, 0, 0)
    );
    assert_eq!(second.definition, updated.definition);
    assert_eq!(workflows.len(), 1);

    let _ = fs::remove_file(path);
}

#[tokio::test]
async fn namespaced_workflow_persists_and_resolves_by_qualified_name() {
    let path = std::env::temp_dir().join(format!(
        "runinator-workflow-namespace-{}.db",
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();

    // two workflows share the bare name "ticket_work" but live in different namespaces.
    let mut core = workflow("ticket_work");
    core.key = Some("core_ticket_work".into());
    core.namespace = Some("core_sdlc".into());
    let mut ops = workflow("ticket_work");
    ops.key = Some("ops_ticket_work".into());
    ops.namespace = Some("ops".into());
    let core = db.upsert_workflow(&core).await.unwrap();
    let ops = db.upsert_workflow(&ops).await.unwrap();
    // distinct namespaces keep them apart rather than colliding on the shared name.
    assert_ne!(core.id, ops.id);
    assert_eq!(core.namespace.as_deref(), Some("core_sdlc"));

    // a qualified subflow target resolves to the matching namespace.
    let resolved = db
        .fetch_workflow_by_name("core_sdlc.core_ticket_work".into())
        .await
        .unwrap()
        .expect("qualified resolution");
    assert_eq!(resolved.id, core.id);
    assert_eq!(resolved.namespace.as_deref(), Some("core_sdlc"));

    // re-upsert by stable key updates in place, not creating a sibling.
    let again = db.upsert_workflow(&core).await.unwrap();
    assert_eq!(again.id, core.id);
    assert_eq!(db.fetch_workflows().await.unwrap().len(), 2);

    let _ = fs::remove_file(path);
}

#[tokio::test]
async fn stable_workflow_key_survives_display_rename_and_namespace_move() {
    let path = std::env::temp_dir().join(format!(
        "runinator-workflow-stable-key-{}.db",
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();

    let mut original = workflow("Reconcile invoices");
    original.key = Some("billing_reconcile".into());
    original.namespace = Some("acme.billing".into());
    let original = db.upsert_workflow(&original).await.unwrap();

    let mut moved = workflow("Nightly reconciliation");
    moved.key = Some("billing_reconcile".into());
    moved.namespace = Some("acme.finance".into());
    let moved = db.upsert_workflow(&moved).await.unwrap();

    assert_eq!(moved.id, original.id);
    assert_eq!(moved.name, "Nightly reconciliation");
    assert_eq!(moved.namespace.as_deref(), Some("acme.finance"));
    assert_eq!(moved.key.as_deref(), Some("billing_reconcile"));
    assert_eq!(db.fetch_workflows().await.unwrap().len(), 1);
    let resolved = db
        .fetch_workflow_by_name("acme.finance.billing_reconcile".into())
        .await
        .unwrap()
        .expect("moved canonical path resolves");
    assert_eq!(resolved.id, original.id);

    let _ = fs::remove_file(path);
}

#[tokio::test]
async fn insert_workflow_creates_sibling_row_sharing_name() {
    let path = std::env::temp_dir().join(format!(
        "runinator-workflow-insert-{}.db",
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let first = db.upsert_workflow(&workflow("pipeline")).await.unwrap();
    let mut copy = workflow("pipeline");
    copy.version = runinator_models::semver::SemVer::new(1, 1, 0);

    let second = db.insert_workflow(&copy).await.unwrap();
    let workflows = db.fetch_workflows().await.unwrap();

    // a fresh row, not an update of the original.
    assert_ne!(second.id, first.id);
    assert_eq!(second.name, first.name);
    assert_eq!(
        second.version,
        runinator_models::semver::SemVer::new(1, 1, 0)
    );
    assert_eq!(workflows.len(), 2);

    let _ = fs::remove_file(path);
}

#[tokio::test]
async fn pipeline_round_trip_create_update_delete() {
    use runinator_models::pipelines::{
        Pipeline, PipelineDefaults, PipelineFailurePolicy, PipelineMemberFailureMode,
    };

    let path = std::env::temp_dir().join(format!(
        "runinator-pipeline-{}.db",
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();

    let member = Uuid::new_v4();
    let org = Uuid::new_v4();
    let created = db
        .upsert_pipeline(&Pipeline {
            id: None,
            name: "Release".into(),
            key: Some("release_train".into()),
            namespace: Some("delivery.production".into()),
            description: Some("ship it".into()),
            org_id: Some(org),
            enabled: true,
            graph: runinator_models::pipelines::PipelineGraph {
                version: runinator_models::pipelines::PIPELINE_GRAPH_VERSION,
                members: vec![runinator_models::pipelines::PipelineMember {
                    workspace: None,
                    key: "member".into(),
                    workflow_id: member,
                    failure_mode: PipelineMemberFailureMode::SilentlyContinue,
                }],
                links: vec![],
                joins: Default::default(),
            },
            concurrency: Default::default(),
            defaults: PipelineDefaults {
                workspace: None,
                on_step_failure: PipelineFailurePolicy::Continue,
                links_enabled_by_default: false,
                default_parameters: runinator_models::json!({ "env": "prod" }),
                max_chain_depth: Some(8),
                default_failure_mode: PipelineMemberFailureMode::Stop,
            },
            metadata: Value::Null,
            created_at: None,
            updated_at: None,
        })
        .await
        .unwrap();
    let id = created.id.unwrap();
    assert_eq!(created.org_id, Some(org));
    assert_eq!(created.graph.members[0].workflow_id, member);
    assert_eq!(
        created
            .graph
            .members
            .first()
            .map(|member| member.failure_mode),
        Some(PipelineMemberFailureMode::SilentlyContinue)
    );
    assert_eq!(
        created.defaults.on_step_failure,
        PipelineFailurePolicy::Continue
    );
    assert!(!created.defaults.links_enabled_by_default);
    assert_eq!(created.defaults.max_chain_depth, Some(8));
    assert_eq!(
        created.defaults.default_failure_mode,
        PipelineMemberFailureMode::Stop
    );

    // update: rename and swap the failure policy; the id and created_at are preserved.
    let mut edit = created.clone();
    edit.name = "Release v2".into();
    edit.defaults.on_step_failure = PipelineFailurePolicy::Halt;
    let updated = db.upsert_pipeline(&edit).await.unwrap();
    assert_eq!(updated.id, Some(id));
    assert_eq!(updated.name, "Release v2");

    // A key-based apply without an id still finds this logical pipeline after a move.
    let mut moved = updated.clone();
    moved.id = None;
    moved.key = Some("release_train".into());
    moved.namespace = Some("delivery.production".into());
    let first_keyed = db.upsert_pipeline(&moved).await.unwrap();
    let mut moved_again = moved;
    moved_again.name = "Production delivery".into();
    moved_again.namespace = Some("delivery".into());
    let moved_again = db.upsert_pipeline(&moved_again).await.unwrap();
    assert_eq!(moved_again.id, first_keyed.id);
    assert_eq!(moved_again.namespace.as_deref(), Some("delivery"));
    assert_eq!(
        updated.defaults.on_step_failure,
        PipelineFailurePolicy::Halt
    );

    let all = db.fetch_pipelines().await.unwrap();
    assert_eq!(all.len(), 1);
    let fetched = db.fetch_pipeline(id).await.unwrap().unwrap();
    assert_eq!(fetched.name, "Production delivery");
    // org ownership: the pipeline is discoverable by its org, and reassignment clears it.
    assert_eq!(db.fetch_pipeline_ids_for_org(org).await.unwrap(), vec![id]);
    db.set_pipeline_org(id, None).await.unwrap();
    assert!(
        db.fetch_pipeline(id)
            .await
            .unwrap()
            .unwrap()
            .org_id
            .is_none()
    );
    assert!(db.fetch_pipeline_ids_for_org(org).await.unwrap().is_empty());

    // deleting a pipeline also removes its pipeline runs and the member workflow-run history;
    // both parent rows use restrict-mode foreign keys.
    let member_workflow = db
        .upsert_workflow(&workflow("pipeline-member"))
        .await
        .unwrap();
    let pipeline_run = db
        .create_pipeline_run(
            id,
            moved_again.clone(),
            runinator_models::json!({}),
            runinator_models::json!({}),
            Default::default(),
            Default::default(),
        )
        .await
        .unwrap();
    let second_run = db
        .create_pipeline_run(
            id,
            moved_again.clone(),
            runinator_models::json!({}),
            runinator_models::json!({}),
            Default::default(),
            Default::default(),
        )
        .await
        .unwrap();
    let search = runinator_models::runs::RunSearch {
        status: Some("queued".into()),
        created_from: pipeline_run.created_at.timestamp(),
        created_to: second_run.created_at.timestamp(),
        descending: true,
        before: None,
        limit: 1,
    };
    let first = db.search_pipeline_runs(search.clone()).await.unwrap();
    assert_eq!(first.len(), 1);
    let second = db
        .search_pipeline_runs(runinator_models::runs::RunSearch {
            before: Some((first[0].created_at.timestamp(), first[0].id)),
            ..search
        })
        .await
        .unwrap();
    assert_eq!(second.len(), 1);
    assert_ne!(first[0].id, second[0].id);
    let member_attempt = db
        .create_pipeline_member_attempt(
            pipeline_run.id,
            "member".into(),
            member_workflow.id.unwrap(),
            1,
            runinator_models::json!({}),
        )
        .await
        .unwrap()
        .unwrap();
    let member_snapshot = db
        .fetch_workflow(member_workflow.id.unwrap())
        .await
        .unwrap()
        .unwrap();
    let _member_run = db
        .create_workflow_vm_run(NewWorkflowVmRun {
            requested_run_id: None,
            replay_seed: None,
            workflow_id: member_workflow.id.unwrap(),
            workflow_snapshot: member_snapshot,
            parameters: runinator_models::json!({}),
            config: runinator_models::json!({}),
            debug: false,
            name: None,
            provenance: Default::default(),
            pipeline_run_id: Some(pipeline_run.id),
            pipeline_member_attempt_id: Some(member_attempt.id),
            module: runinator_models::workflow_vm::WorkflowModule::new(vec![
                runinator_models::workflow_vm::WorkflowInstruction::Return,
            ]),
            instruction_pointer: 0,
        })
        .await
        .unwrap();
    db.delete_pipeline(id).await.unwrap();
    assert!(db.fetch_pipeline(id).await.unwrap().is_none());
    assert!(db.fetch_pipelines().await.unwrap().is_empty());
    assert!(db.fetch_recent_pipeline_runs(100).await.unwrap().is_empty());
    assert!(db.fetch_recent_workflow_runs(100).await.unwrap().is_empty());

    let _ = std::fs::remove_file(path);
}
