use super::*;
use runinator_models::invocation::InvocationFunction;
use uuid::Uuid;

fn binding() -> PackageBinding {
    PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::from_u128(1),
        package_name: "tools".into(),
        namespace: Some("tests".into()),
        version_id: Uuid::from_u128(2),
        version: runinator_models::packages::PROVISIONAL_PACKAGE_VERSION,
        export_id: Uuid::from_u128(3),
        export_name: "run".into(),
        artifact_digest: "sha256:fixed".into(),
        authoring_provider: None,
    }
}

fn call(binding: &PackageBinding) -> InvocationInstruction {
    InvocationInstruction::Call {
        target: CallableTarget::Packaged {
            binding: binding.clone(),
        },
        argc: 0,
        names: vec![],
        policy: None,
    }
}

#[test]
fn provisional_transform_visits_every_executable_pin_and_updates_owned_source_selectors() {
    let binding = binding();
    let mut module = InvocationModule::new(InvocationProgram::new(vec![
        call(&binding),
        InvocationInstruction::Closure {
            params: vec![],
            body: InvocationProgram::new(vec![call(&binding)]),
        },
    ]));
    module.functions.push(InvocationFunction {
        name: "nested".into(),
        params: vec![],
        body: InvocationProgram::new(vec![call(&binding)]),
        max_depth: None,
    });
    let mut workflow: WorkflowDefinition = runinator_models::json!({"name":"pins","key":"pins","namespace":"tests","definition":{
        "nodes":[
            {"id":"action","kind":"action","action":{"provider":"packages","function":"invoke","package_binding":binding,"configuration":{"input":{"version":"user-owned"}}},
                "compensation":{"provider":"packages","function":"invoke","package_binding":binding}},
            {"id":"compute","kind":"invocation","parameters":{"module":module,"source":[{"$return":{"$call":format!("packages.tests.tools@{}.run", binding.version),"args":[],"names":[]}}]}}
        ],"metadata":{"functions":[{"name":"helper","body":{"$call":format!("packages.tests.tools@{}.run", binding.version),"args":[]},"program":[{"$return":{"$call":format!("packages.tests.tools@{}.run", binding.version),"args":[]}}]}],"execution_packages":{"workspace.checkpoint":binding},"rexrap":{"imports":[{"kind":"packages","path":"tests.tools","alias":"tools","revision":binding.version}]}}
    }}).decode().unwrap();
    let mut visited = Vec::new();
    transform_package_bindings(&mut workflow, |name, pin| {
        visited.push(name.to_owned());
        pin.version = 7;
        pin.version_id = Uuid::from_u128(700);
        pin.export_id = Uuid::from_u128(900);
        Ok(())
    })
    .unwrap();
    assert_eq!(visited.len(), 6);
    let pins = package_bindings(&workflow).unwrap();
    assert_eq!(pins.len(), 6);
    assert!(
        pins.iter()
            .all(|(_, pin)| pin.version == 7 && !pin.is_provisional())
    );
    assert_eq!(
        workflow.definition.nodes[1].parameters["source"][0]["$return"]["$call"].as_str(),
        Some("packages.tests.tools@7.run")
    );
    assert_eq!(
        workflow.definition.metadata["rexrap"]["imports"][0]["revision"].as_i64(),
        Some(7)
    );
    assert_eq!(
        workflow.definition.metadata["functions"][0]["body"]["$call"].as_str(),
        Some("packages.tests.tools@7.run")
    );
    assert_eq!(
        workflow.definition.metadata["functions"][0]["program"][0]["$return"]["$call"].as_str(),
        Some("packages.tests.tools@7.run")
    );
    assert_eq!(
        workflow.definition.nodes[0]
            .action
            .as_ref()
            .unwrap()
            .configuration["input"]["version"]
            .as_str(),
        Some("user-owned")
    );
}

#[test]
fn admitted_provider_calls_keep_their_original_pins_after_promotion() {
    let mut first = PackageCatalogEntry {
        implementation: Default::default(),
        package_id: Uuid::from_u128(1),
        package_name: "tools".into(),
        namespace: Some("tests".into()),
        version_id: Uuid::from_u128(2),
        version: 1,
        export_id: Uuid::from_u128(3),
        export_name: "run".into(),
        artifact_digest: "sha256:fixed".into(),
        description: None,
        input: vec![],
        output: vec![],
        aliases: vec!["latest".into()],
        provider: Some(runinator_models::providers::ProviderMetadata {
            name: "demo".into(),
            actions: vec![runinator_models::providers::ActionMetadata::new(
                "run", "demo",
            )],
            metadata: Default::default(),
        }),
    };
    let mut next = first.clone();
    next.version = 2;
    next.version_id = Uuid::from_u128(4);
    next.export_id = Uuid::from_u128(5);
    next.aliases.clear();
    let mut workflow: WorkflowDefinition = runinator_models::json!({"name":"pins","key":"pins","namespace":"tests","definition":{"nodes":[{
        "id":"action","kind":"action","action":{"provider":"demo","function":"run","configuration":{}},"compensation":{"provider":"demo","function":"run"}
    }]}}).decode().unwrap();
    bind_workflow_packages(&mut workflow, &[first.clone(), next.clone()]).unwrap();
    assert!(
        package_bindings(&workflow)
            .unwrap()
            .iter()
            .all(|(_, pin)| pin.version == 1)
    );
    first.aliases.clear();
    next.aliases.push("latest".into());
    bind_workflow_packages(&mut workflow, &[first, next]).unwrap();
    assert!(
        package_bindings(&workflow)
            .unwrap()
            .iter()
            .all(|(_, pin)| pin.version == 1)
    );
}

#[test]
fn durable_std_intrinsics_pin_packages_and_keep_pure_and_local_calls_in_process() {
    let entry = PackageCatalogEntry {
        implementation: Default::default(),
        package_id: Uuid::from_u128(10),
        package_name: "std".into(),
        namespace: Some("runinator.builtin".into()),
        version_id: Uuid::from_u128(11),
        version: 1,
        export_id: Uuid::from_u128(12),
        export_name: "http_get".into(),
        artifact_digest: "sha256:fixed".into(),
        description: None,
        aliases: vec!["latest".into()],
        output: vec![],
        input: vec![runinator_models::providers::ParameterMetadata::required(
            "url",
            runinator_models::types::RuninatorType::String,
        )],
        provider: Some(runinator_models::providers::ProviderMetadata {
            name: "std".into(),
            actions: vec![
                runinator_models::providers::ActionMetadata::new("http_get", "HTTP fixture")
                    .with_parameters(vec![
                        runinator_models::providers::ParameterMetadata::required(
                            "url",
                            runinator_models::types::RuninatorType::String,
                        ),
                    ]),
            ],
            metadata: Default::default(),
        }),
    };
    let invoke = |name: &str| InvocationInstruction::Call {
        target: CallableTarget::Intrinsic { name: name.into() },
        argc: 1,
        names: vec![],
        policy: None,
    };
    let module = InvocationModule::new(InvocationProgram::new(vec![
        invoke("http_get"),
        invoke("upper"),
        invoke("env"),
        InvocationInstruction::Closure {
            params: vec![],
            body: InvocationProgram::new(vec![invoke("http_get")]),
        },
    ]));
    let mut workflow:WorkflowDefinition = runinator_models::json!({"name":"std pins","key":"std_pins","definition":{"nodes":[{"id":"compute","kind":"invocation","parameters":{"module":module}}]}}).decode().unwrap();
    assert!(
        bind_workflow_packages(&mut workflow.clone(), &[])
            .unwrap_err()
            .contains("requires a promoted std package")
    );
    bind_workflow_packages(&mut workflow, std::slice::from_ref(&entry)).unwrap();
    let module: InvocationModule = workflow.definition.nodes[0].parameters["module"]
        .decode()
        .unwrap();
    assert!(
        matches!(&module.entry.instructions[0], InvocationInstruction::Call{target:CallableTarget::Packaged{binding}, names, ..} if binding.export_id==entry.export_id && names==&["url"])
    );
    assert!(
        matches!(&module.entry.instructions[1], InvocationInstruction::Call{target:CallableTarget::Intrinsic{name}, ..} if name=="upper")
    );
    assert!(
        matches!(&module.entry.instructions[2], InvocationInstruction::Call{target:CallableTarget::Intrinsic{name}, ..} if name=="env")
    );
    assert_eq!(package_bindings(&workflow).unwrap().len(), 2);
    bind_workflow_packages(&mut workflow, &[]).unwrap();
    let mut callable = runinator_compute::CallableCatalog::builtin();
    callable.add_packages(std::slice::from_ref(&entry)).unwrap();
    assert!(
        matches!(callable.target_for("http_get"),CallableTarget::Packaged{binding} if binding.export_id==entry.export_id)
    );
    assert!(callable.resolve("upper").unwrap().is_in_process());
    assert!(callable.resolve("env").unwrap().is_in_process());
}
