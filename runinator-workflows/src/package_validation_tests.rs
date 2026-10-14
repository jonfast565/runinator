//! Pinned schemas remain authoritative after a promotion.
use super::*;
use runinator_models::{
    json,
    providers::{ActionMetadata, ParameterMetadata},
    workflows::{WorkflowAction, WorkflowGraph},
};

#[test]
fn validates_pinned_input_against_its_version_instead_of_the_promoted_provider() {
    let entry = PackageCatalogEntry {
        implementation: Default::default(),
        package_id: uuid::Uuid::from_u128(1),
        package_name: "example".into(),
        namespace: Some("test".into()),
        version_id: uuid::Uuid::from_u128(2),
        version: 1,
        export_id: uuid::Uuid::from_u128(3),
        export_name: "call".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        description: None,
        input: vec![ParameterMetadata::required("value", RuninatorType::Integer)],
        output: vec![],
        aliases: vec![],
        provider: None,
    };
    let mut graph = WorkflowGraph::from_value(json!({"start":"start","nodes":[
        {"id":"start","kind":"start","transitions":{"next":{"$node":"call"}}},
        {"id":"call","kind":"action","action":{"provider":"packages","function":"invoke","configuration":{"input":{"value":7}}},"transitions":{"on_success":{"$node":"end"}}},
        {"id":"end","kind":"end"}
    ]})).unwrap();
    graph.nodes[1].action.as_mut().unwrap().package_binding = Some(entry.binding());
    let mut workflow = WorkflowDefinition {
        id: None,
        name: "test".into(),
        key: Some("test".into()),
        namespace: Some("test".into()),
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        output_type: Default::default(),
        definition: graph,
        created_at: None,
        updated_at: None,
    };
    let promoted = ProviderMetadata {
        name: "packages.test.example".into(),
        actions: vec![
            ActionMetadata::new("call", "promoted").with_parameters(vec![
                ParameterMetadata::required("value", RuninatorType::String),
            ]),
        ],
        metadata: Default::default(),
    };
    assert!(
        validate_workflow_packages(
            &workflow,
            std::slice::from_ref(&promoted),
            std::slice::from_ref(&entry),
            &RuninatorType::Any
        )
        .is_ok()
    );
    let action: &mut WorkflowAction = workflow.definition.nodes[1].action.as_mut().unwrap();
    action.configuration =
        runinator_models::workflows::WorkflowObject::from_value(json!({"input":{"value":"wrong"}}))
            .unwrap();
    assert!(
        validate_workflow_packages(&workflow, &[promoted], &[entry], &RuninatorType::Any).is_err()
    );
}

#[test]
fn pinned_actions_reject_incomplete_explicit_provider_metadata() {
    let entry = PackageCatalogEntry {
        implementation: Default::default(),
        package_id: uuid::Uuid::from_u128(21),
        package_name: "example".into(),
        namespace: None,
        version_id: uuid::Uuid::from_u128(22),
        version: 1,
        export_id: uuid::Uuid::from_u128(23),
        export_name: "call".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        description: None,
        input: vec![],
        output: vec![],
        aliases: vec![],
        provider: Some(ProviderMetadata {
            name: "example".into(),
            actions: vec![],
            metadata: Default::default(),
        }),
    };
    let graph = WorkflowGraph::from_value(json!({"start":"start","nodes":[
        {"id":"start","kind":"start","transitions":{"next":{"$node":"call"}}},
        {"id":"call","kind":"action","action":{"provider":"packages","function":"invoke","package_binding":entry.binding(),"configuration":{"input":{}}},"transitions":{"on_success":{"$node":"end"}}},
        {"id":"end","kind":"end"}
    ]})).unwrap();
    let workflow = WorkflowDefinition {
        id: None,
        name: "missing contract".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        output_type: Default::default(),
        definition: graph,
        created_at: None,
        updated_at: None,
    };
    let error =
        validate_workflow_packages(&workflow, &[], &[entry], &RuninatorType::Any).unwrap_err();
    assert!(error.to_string().contains("does not declare export 'call'"));
}

#[test]
fn whole_input_refs_are_checked_as_frozen_schemas_without_expanding_optional_fields() {
    let entry = PackageCatalogEntry {
        implementation: Default::default(),
        package_id: uuid::Uuid::from_u128(10),
        package_name: "typed".into(),
        namespace: Some("test".into()),
        version_id: uuid::Uuid::from_u128(11),
        version: 1,
        export_id: uuid::Uuid::from_u128(12),
        export_name: "call".into(),
        artifact_digest: "sha256:fixed".into(),
        description: None,
        input: vec![
            ParameterMetadata::required("value", RuninatorType::Integer),
            ParameterMetadata::optional("env", RuninatorType::Map(Box::new(RuninatorType::String)))
                .with_default(json!({})),
        ],
        output: vec![],
        aliases: vec![],
        provider: None,
    };
    let graph = WorkflowGraph::from_value(json!({"start":"start","nodes":[
        {"id":"start","kind":"start","transitions":{"next":{"$node":"call"}}},
        {"id":"call","kind":"action","action":{"provider":"packages","function":"invoke","package_binding":entry.binding(),"configuration":{"input":{"$ref":{"params":[]}}}},"transitions":{"on_success":{"$node":"end"}}},
        {"id":"end","kind":"end"}
    ]})).unwrap();
    let mut workflow = WorkflowDefinition {
        id: None,
        name: "whole".into(),
        key: Some("whole".into()),
        namespace: Some("test".into()),
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: entry.action_metadata().unwrap().parameters_type(),
        output_type: Default::default(),
        definition: graph,
        created_at: None,
        updated_at: None,
    };
    validate_workflow_packages(
        &workflow,
        &[],
        std::slice::from_ref(&entry),
        &RuninatorType::Any,
    )
    .unwrap();
    assert_eq!(
        workflow.definition.nodes[1]
            .action
            .as_ref()
            .unwrap()
            .configuration["input"],
        json!({"$ref":{"params":[]}})
    );
    workflow.input_type = RuninatorType::typed_structure([(
        "value",
        runinator_models::types::RuninatorField::optional(RuninatorType::Integer),
    )]);
    assert!(
        validate_workflow_packages(
            &workflow,
            &[],
            std::slice::from_ref(&entry),
            &RuninatorType::Any
        )
        .is_err()
    );
    workflow.input_type = RuninatorType::structure([("value", RuninatorType::String)]);
    assert!(validate_workflow_packages(&workflow, &[], &[entry], &RuninatorType::Any).is_err());
}
