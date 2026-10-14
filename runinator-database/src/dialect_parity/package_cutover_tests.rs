use super::*;
use runinator_models::packages::{
    NewPackage, NewPackageExport, NewPackageVersion, PackageArtifact, PackageRuntimeSpec,
};

pub(super) async fn lifecycle<T: DatabaseImpl + WorkflowVmStore>(db: &T) {
    let artifact = PackageArtifact {
        digest: format!("sha256:{}", "e".repeat(64)),
        size_bytes: 1,
        uri: "blob://packages/cutover.zip".into(),
        media_type: "application/zip".into(),
        created_at: Utc::now(),
    };
    db.upsert_package_artifact(&artifact).await.unwrap();
    let provider = runinator_models::providers::ProviderMetadata {
        name: "cutover_provider".into(),
        actions: vec![runinator_models::providers::ActionMetadata::new(
            "run",
            "cutover fixture",
        )],
        metadata: Default::default(),
    };
    let version = db
        .publish_package_version(&NewPackageVersion {
            package: NewPackage {
                name: "cutover-provider".into(),
                namespace: Some("runinator.builtin".into()),
                description: None,
                org_id: None,
            },
            artifact_digest: artifact.digest.clone(),
            runtime: PackageRuntimeSpec::new("python3.13"),
            manifest: runinator_models::json!({"provider":provider}),
            exports: vec![NewPackageExport {
                implementation: Default::default(),
                name: "run".into(),
                handler: "actions.run".into(),
                description: None,
                input: vec![],
                output: vec![],
                limits: Default::default(),
            }],
            alias: Some("latest".into()),
        })
        .await
        .unwrap();
    db.publish_package_version(&NewPackageVersion {
        package: NewPackage {
            name: "cutover-workspace".into(),
            namespace: Some("runinator.builtin".into()),
            description: None,
            org_id: None,
        },
        artifact_digest: artifact.digest.clone(),
        runtime: PackageRuntimeSpec::new("python3.13"),
        manifest: json!({"provider": {
            "name": "workspace",
            "actions": [runinator_models::providers::ActionMetadata::new("checkpoint", "cutover fixture")],
            "metadata": {}
        }}),
        exports: vec![NewPackageExport {
            implementation: Default::default(),
            name: "checkpoint".into(),
            handler: "actions.checkpoint".into(),
            description: None,
            input: vec![],
            output: vec![],
            limits: Default::default(),
        }],
        alias: Some("latest".into()),
    })
    .await
    .unwrap();
    let workspace_default = json!({"key": "snapshot-default", "create": true});
    let node_workspace = json!({"key": "node-override", "access": "read"});
    let mut workflow = sample_workflow("package-cutover");
    workflow.definition = WorkflowGraph::from_value(runinator_models::json!({"nodes":[{
        "id":"native", "kind":"action", "action":{"provider":"cutover_provider","function":"run","configuration":{"function_binding":"user-owned"}, "workspace_affinity": node_workspace}
    }], "metadata": {"workspace": workspace_default}})).unwrap();
    let workflow = db.upsert_workflow(&workflow).await.unwrap();
    let original_digest = WorkflowRevision::contract_digest(
        workflow.version,
        &workflow.input_type,
        &workflow.output_type,
        &workflow.definition,
    );
    let revision = db
        .insert_workflow_revision(&WorkflowRevision {
            id: Uuid::nil(),
            workflow_id: workflow.id.unwrap(),
            revision: 0,
            digest: original_digest.clone(),
            version: workflow.version,
            name: workflow.name.clone(),
            input_type: workflow.input_type.clone(),
            output_type: workflow.output_type.clone(),
            definition: workflow.definition.clone(),
            source: RevisionSource::Api,
            actor_id: None,
            actor_kind: "system".into(),
            note: None,
            created_at: None,
        })
        .await
        .unwrap()
        .unwrap();
    let mut parent = sample_workflow("package-cutover-parent");
    parent.definition = WorkflowGraph::from_value(json!({"nodes":[{"id":"child", "kind":"subflow", "subflow":{
        "target":{"kind":"workflow","id":workflow.id.unwrap(),"revision_pin":{"revision":revision.revision,"digest":original_digest}}
    }}]})).unwrap();
    let parent = db.upsert_workflow(&parent).await.unwrap();
    let parent_digest = WorkflowRevision::contract_digest(
        parent.version,
        &parent.input_type,
        &parent.output_type,
        &parent.definition,
    );
    let parent_revision = db
        .insert_workflow_revision(&WorkflowRevision {
            id: Uuid::nil(),
            workflow_id: parent.id.unwrap(),
            revision: 0,
            digest: parent_digest.clone(),
            version: parent.version,
            name: parent.name.clone(),
            input_type: parent.input_type.clone(),
            output_type: parent.output_type.clone(),
            definition: parent.definition.clone(),
            source: RevisionSource::Api,
            actor_id: None,
            actor_kind: "system".into(),
            note: None,
            created_at: None,
        })
        .await
        .unwrap()
        .unwrap();
    let parent_run = create_test_vm_run(
        db,
        parent.clone(),
        WorkflowModule::new(vec![WorkflowInstruction::Effect {
            request: WorkflowEffectRequest::ChildRun {
                workflow_id: workflow.id.unwrap(),
                workflow_revision: Some(revision.revision),
                workflow_revision_digest: Some(original_digest.clone()),
                input: Value::Null,
                wait: true,
                reuse_open_run: false,
                run_name: None,
            },
        }]),
    )
    .await;
    let cipher = runinator_secrets::secret_cipher::SecretCipher::process_default();
    db.upsert_setting(None, SettingKind::Config, "foreign_languages".into(), "python".into(),
        cipher.encrypt(&serde_json::to_vec(&json!({"value":{"image":"python:3.13", "setup_script":"install"},
            "schema":{"type":"object","properties":{"setup_script":{"type":"string"}},"required":["setup_script"]}})).unwrap()),
        Utc::now().timestamp()).await.unwrap();
    let request = WorkflowEffectRequest::Action {
        provider: "cutover_provider".into(),
        function: "run".into(),
        input: json!({"function_binding":"user-owned"}),
        timeout_seconds: None,
        retry: Default::default(),
        tags: vec![],
        required_labels: Default::default(),
        workspace_affinity: Some(node_workspace.clone()),
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    };
    let module = WorkflowModule::new(vec![
        WorkflowInstruction::Effect {
            request: request.clone(),
        },
        WorkflowInstruction::Return,
    ]);
    assert!(
        serde_json::to_value(&module)
            .unwrap()
            .get("workspace_affinity")
            .is_none()
    );
    let run = create_test_vm_run(db, workflow.clone(), module.clone()).await;
    let frozen_affinity = json!({"$workspace_default": {"key": "already-frozen"}});
    let mut frozen_module = module.clone();
    frozen_module.workspace_affinity = Some(frozen_affinity.clone());
    let frozen_run = create_test_vm_run(db, workflow.clone(), frozen_module).await;
    let mut no_default = workflow.clone();
    no_default.definition.metadata = json!({});
    let no_default_run = create_test_vm_run(db, no_default, module.clone()).await;
    let mut null_default = workflow.clone();
    null_default.definition.metadata = json!({"workspace": null});
    let null_default_run = create_test_vm_run(db, null_default, module.clone()).await;
    let root = db
        .fetch_workflow_continuations(run.id)
        .await
        .unwrap()
        .remove(0);
    let runinator_runtime::WorkflowVmStep::Yield {
        continuation,
        effect_id,
        sequence,
        ..
    } = runinator_runtime::step_workflow_vm(&module, root)
    else {
        panic!("expected native action");
    };
    let now = Utc::now().timestamp();
    let effect = WorkflowEffect {
        version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
        id: effect_id,
        workflow_run_id: run.id,
        continuation_id: continuation.id,
        sequence,
        attempt: 0,
        node_id: None,
        timeline_category: Default::default(),
        request: request.clone(),
        status: WorkflowEffectStatus::Requested,
        current_executor_replica_id: None,
        last_executor_replica_id: None,
        result: None,
        message: None,
        created_at: now,
        updated_at: now,
        finished_at: None,
    };
    let command = EffectCommand {
        version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
        command_id: Uuid::now_v7(),
        effect_id,
        workflow_run_id: run.id,
        continuation_id: continuation.id,
        attempt: 0,
        request,
        executor: runinator_comm::EffectExecutor::Provider,
        target: Default::default(),
        trace_id: Uuid::now_v7(),
        trace_context: Default::default(),
        idempotency_key: effect.idempotency_key(),
        notification_delivery_id: None,
    };
    db.suspend_on_effect(continuation, effect, command)
        .await
        .unwrap();
    let catalog = db.fetch_package_catalog().await.unwrap();
    db.complete_package_cutover(&catalog).await.unwrap();
    let upgraded = db
        .fetch_workflow(workflow.id.unwrap())
        .await
        .unwrap()
        .unwrap();
    let action = upgraded.definition.nodes[0].action.as_ref().unwrap();
    assert_eq!(action.provider, "packages");
    assert_eq!(action.function, "invoke");
    assert_eq!(
        action.package_binding.as_ref().unwrap().version_id,
        version.id
    );
    assert_eq!(
        action.configuration.as_value()["input"]["function_binding"],
        Value::from("user-owned")
    );
    let upgraded_revision = db
        .fetch_workflow_revision(workflow.id.unwrap(), revision.revision)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(upgraded_revision.id, revision.id);
    assert_ne!(upgraded_revision.digest, original_digest);
    assert_eq!(
        upgraded_revision.digest,
        WorkflowRevision::contract_digest(
            upgraded_revision.version,
            &upgraded_revision.input_type,
            &upgraded_revision.output_type,
            &upgraded_revision.definition
        )
    );
    let upgraded_parent = db
        .fetch_workflow_revision(parent.id.unwrap(), parent_revision.revision)
        .await
        .unwrap()
        .unwrap();
    let pin = upgraded_parent.definition.nodes[0]
        .subflow
        .target
        .as_ref()
        .unwrap()
        .revision_pin
        .as_ref()
        .unwrap();
    assert_eq!(pin.revision, revision.revision);
    assert_eq!(pin.digest, upgraded_revision.digest);
    assert_ne!(upgraded_parent.digest, parent_digest);
    assert_eq!(
        upgraded_parent.digest,
        WorkflowRevision::contract_digest(
            upgraded_parent.version,
            &upgraded_parent.input_type,
            &upgraded_parent.output_type,
            &upgraded_parent.definition
        )
    );
    let parent_module = db
        .fetch_workflow_module(parent_run.id)
        .await
        .unwrap()
        .unwrap();
    let WorkflowInstruction::Effect {
        request:
            WorkflowEffectRequest::ChildRun {
                workflow_revision_digest,
                ..
            },
    } = &parent_module.instructions[0]
    else {
        panic!("expected child-run pin");
    };
    assert_eq!(
        workflow_revision_digest.as_deref(),
        Some(upgraded_revision.digest.as_str())
    );
    let setting = db
        .fetch_setting(
            None,
            SettingKind::Config,
            "foreign_languages".into(),
            "python".into(),
        )
        .await
        .unwrap()
        .unwrap();
    let config: serde_json::Value =
        serde_json::from_slice(&cipher.try_decrypt(&setting.value).unwrap()).unwrap();
    assert_eq!(
        config["value"]["prepare"],
        serde_json::json!([["bash", "-eu", "-c", "install"]])
    );
    assert!(config["schema"]["properties"].get("setup_script").is_none());
    let snapshot = db
        .fetch_workflow_run(run.id)
        .await
        .unwrap()
        .unwrap()
        .workflow_snapshot
        .unwrap();
    assert_eq!(snapshot.definition, upgraded.definition);
    let module = db.fetch_workflow_module(run.id).await.unwrap().unwrap();
    assert_eq!(
        module.workspace_affinity,
        Some(json!({"$workspace_default": workspace_default}))
    );
    assert_eq!(
        db.fetch_workflow_module(frozen_run.id)
            .await
            .unwrap()
            .unwrap()
            .workspace_affinity,
        Some(frozen_affinity)
    );
    assert_eq!(
        db.fetch_workflow_module(no_default_run.id)
            .await
            .unwrap()
            .unwrap()
            .workspace_affinity,
        None
    );
    assert_eq!(
        db.fetch_workflow_module(null_default_run.id)
            .await
            .unwrap()
            .unwrap()
            .workspace_affinity,
        Some(json!({"$workspace_default": null}))
    );
    let WorkflowInstruction::Effect { request } = &module.instructions[0] else {
        panic!("expected migrated effect instruction");
    };
    let WorkflowEffectRequest::Action {
        provider,
        function,
        package_binding,
        input,
        workspace_affinity,
        ..
    } = request
    else {
        panic!("expected migrated action");
    };
    assert_eq!(
        (provider.as_str(), function.as_str()),
        ("packages", "invoke")
    );
    assert_eq!(package_binding.as_ref().unwrap().version_id, version.id);
    assert_eq!(workspace_affinity.as_ref(), Some(&node_workspace));
    assert_eq!(
        input["input"]["function_binding"],
        Value::from("user-owned")
    );
    assert_eq!(
        db.fetch_workflow_effect(effect_id)
            .await
            .unwrap()
            .unwrap()
            .request,
        *request
    );
    // Completion is durable: a later startup does not retarget pins or need the old catalog.
    db.complete_package_cutover(&[]).await.unwrap();
    assert_eq!(
        db.fetch_workflow(workflow.id.unwrap())
            .await
            .unwrap()
            .unwrap()
            .definition,
        upgraded.definition
    );
}
