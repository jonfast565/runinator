//! workflow graph lowering.

use super::*;
use runinator_models::invocation::{
    CallableTarget, InvocationInstruction, InvocationModule, InvocationProgram,
};
use runinator_models::packages::PackageBinding;
use runinator_models::workflows::{
    WorkflowAction, WorkflowGraph, WorkflowRetry, WorkflowTransitions,
};
use std::collections::BTreeMap;

#[test]
fn compiles_graph_blocks_with_complete_source_map() {
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "linear".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("end")),
                node("end", WorkflowNodeKind::End, None),
            ],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };
    let module = compile_workflow_module(&definition).unwrap();
    assert_eq!(module.source_map.len(), 2);
    assert!(
        (0..module.instructions.len()).all(|ip| module.graph_location(ip).is_some()),
        "every instruction must map back to an authoring node"
    );
    assert!(matches!(
        module.instructions.last(),
        Some(WorkflowInstruction::Return)
    ));

    // This is both the compiler golden and the persisted-module wire contract.  In
    // particular, the forward graph edge is fixed up to the first instruction in `end`, not
    // to the next instruction emitted while lowering `start`.
    assert_eq!(
        serde_json::to_string(&module).unwrap(),
        r#"{"version":1,"instructions":[{"op":"debug_boundary","label":"start"},{"op":"enter_node","node_id":"start"},{"op":"jump","target":3},{"op":"debug_boundary","label":"end"},{"op":"enter_node","node_id":"end"},{"op":"return"}],"source_map":[{"version":1,"instruction_start":0,"instruction_end":3,"node_id":"start","exit_instruction_pointer":2},{"version":1,"instruction_start":3,"instruction_end":6,"node_id":"end"}]}"#
    );
    let decoded: WorkflowModule =
        serde_json::from_str(&serde_json::to_string(&module).unwrap()).unwrap();
    assert_eq!(decoded, module);
}

#[test]
fn fixes_a_terminal_failure_edge_to_the_fail_block() {
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "failure".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("fail")),
                node("fail", WorkflowNodeKind::Fail, None),
                node("end", WorkflowNodeKind::End, None),
            ],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };

    let module = compile_workflow_module(&definition).unwrap();
    assert!(matches!(
        module.instructions[2],
        WorkflowInstruction::Jump { target: 3 }
    ));
    assert!(matches!(
        module.instructions[5],
        WorkflowInstruction::Fail { .. }
    ));
    assert_eq!(module.graph_location(5).unwrap().node_id, "fail");
}

#[test]
fn the_source_map_is_ordered_and_covers_every_instruction() {
    // `graph_location` bisects, which is only correct while the ranges stay sorted and
    // disjoint. compile something with branches, a guard, and a loop so the layout is not
    // trivially linear.
    let mut action = node("call", WorkflowNodeKind::Action, Some("end"));
    action.action = Some(WorkflowAction {
        provider: "github".into(),
        function: "deploy".into(),
        timeout_seconds: 30,
        configuration: Default::default(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    });
    action.transitions.on_failure = Some(WorkflowNodeRef::new("recover"));
    action.transitions.on_timeout = Some(WorkflowNodeRef::new("slow"));
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "ordered".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("call")),
                action,
                node("recover", WorkflowNodeKind::End, None),
                node("slow", WorkflowNodeKind::End, None),
                node("end", WorkflowNodeKind::End, None),
            ],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };
    let module = compile_workflow_module(&definition).unwrap();

    assert!(
        module.source_map_is_ordered(),
        "source map is out of order or overlapping: {:?}",
        module.source_map
    );
    // and the bisection agrees with a linear scan at every instruction.
    for ip in 0..module.instructions.len() {
        let scanned = module
            .source_map
            .iter()
            .find(|entry| entry.instruction_start <= ip && ip < entry.instruction_end);
        assert_eq!(
            module.graph_location(ip).map(|entry| &entry.node_id),
            scanned.map(|entry| &entry.node_id),
            "bisection disagrees with a scan at instruction {ip}"
        );
    }
}

#[test]
fn failure_edges_compile_into_a_guard_that_routes_by_classification() {
    let mut action = node("call", WorkflowNodeKind::Action, Some("end"));
    action.action = Some(WorkflowAction {
        provider: "github".into(),
        function: "deploy".into(),
        timeout_seconds: 30,
        configuration: Default::default(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    });
    action.transitions.on_failure = Some(WorkflowNodeRef::new("recover"));
    action.transitions.on_timeout = Some(WorkflowNodeRef::new("slow"));
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "edges".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("call")),
                action,
                node("recover", WorkflowNodeKind::End, None),
                node("slow", WorkflowNodeKind::End, None),
                node("end", WorkflowNodeKind::End, None),
            ],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };

    let module = compile_workflow_module(&definition).unwrap();
    let Some(WorkflowInstruction::BeginTry {
        try_key,
        catch,
        on_timeout,
        on_reject,
        finally,
    }) = module
        .instructions
        .iter()
        .find(|instruction| matches!(instruction, WorkflowInstruction::BeginTry { .. }))
    else {
        panic!("a node with failure edges must open a guard");
    };
    assert_eq!(try_key, "call#edge");
    assert_eq!(*finally, None);
    assert_eq!(*on_reject, None, "no on_reject edge was authored");

    // each landing block closes the guard before jumping, so a re-entered node opens a fresh
    // one instead of finding the previous visit's.
    let recover = catch.expect("an on_failure edge was authored");
    assert!(matches!(
        module.instructions[recover],
        WorkflowInstruction::EndTry { .. }
    ));
    let WorkflowInstruction::Jump { target } = module.instructions[recover + 1] else {
        panic!("the on_failure landing must jump to its authored target");
    };
    assert_eq!(module.graph_location(target).unwrap().node_id, "recover");

    // the landing block is attributed to its node *and* names the edge that reached it, which
    // is what the cursors endpoint shows an operator.
    let recover_location = module.graph_location(recover).unwrap();
    assert_eq!(recover_location.node_id, "call");
    assert_eq!(recover_location.edge_label.as_deref(), Some("on_failure"));

    let timeout = on_timeout.unwrap();
    assert_eq!(
        module
            .graph_location(timeout)
            .unwrap()
            .edge_label
            .as_deref(),
        Some("on_timeout")
    );
    assert!(matches!(
        module.instructions[timeout],
        WorkflowInstruction::EndTry { .. }
    ));
    let WorkflowInstruction::Jump { target } = module.instructions[timeout + 1] else {
        panic!("the on_timeout landing must jump to its authored target");
    };
    assert_eq!(module.graph_location(target).unwrap().node_id, "slow");

    // and the success path closes the same guard before taking `next`.
    let end_try = module
        .instructions
        .iter()
        .position(|instruction| matches!(instruction, WorkflowInstruction::EndTry { .. }))
        .unwrap();
    assert_eq!(module.graph_location(end_try).unwrap().node_id, "call");
    assert_eq!(
        module.graph_location(end_try).unwrap().edge_label,
        None,
        "a node's own block is not an edge landing"
    );
    let WorkflowInstruction::Jump { target } = module.instructions[end_try + 1] else {
        panic!("the guarded body must jump on to `next`");
    };
    assert_eq!(module.graph_location(target).unwrap().node_id, "end");
}

#[test]
fn declared_interrupt_handlers_compile_into_the_module_and_a_safe_point() {
    let mut action = node("call", WorkflowNodeKind::Action, Some("end"));
    action.action = Some(WorkflowAction {
        provider: "github".into(),
        function: "deploy".into(),
        timeout_seconds: 30,
        configuration: Default::default(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    });
    let mut handler = node("halt", WorkflowNodeKind::Interrupt, Some("give_up"));
    handler.kind = WorkflowNodeKind::Interrupt;
    let mut resume = node("give_up", WorkflowNodeKind::Resume, None);
    resume.parameters = serde_json::from_value(serde_json::json!({ "mode": "fail" })).unwrap();
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "interrupts".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("call")),
                action,
                node("end", WorkflowNodeKind::End, None),
                handler,
                resume,
            ],
            metadata: serde_json::from_value(serde_json::json!({
                "interrupts": [{ "on": "external", "handler": "halt" }]
            }))
            .unwrap(),
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };

    let module = compile_workflow_module(&definition).unwrap();
    // the handler table is frozen into the module, so a run keeps the handlers it started with
    // even after the definition is edited.
    assert_eq!(module.interrupt_handlers.len(), 1);
    let compiled = &module.interrupt_handlers[0];
    assert_eq!(compiled.source, InterruptSource::External);
    assert_eq!(
        module.graph_location(compiled.target).unwrap().node_id,
        "halt"
    );

    // an interruptible node gets a safe point; `start` and the terminals do not.
    let checks: Vec<&str> = module
        .instructions
        .iter()
        .enumerate()
        .filter(|(_, instruction)| {
            matches!(instruction, WorkflowInstruction::CheckInterrupt { .. })
        })
        .map(|(ip, _)| module.graph_location(ip).unwrap().node_id.as_str())
        .collect();
    assert_eq!(checks, vec!["call"]);

    // and the region's `resume` is a real opcode, not a no-op pure node.
    assert!(module.instructions.iter().any(|instruction| matches!(
        instruction,
        WorkflowInstruction::ResumeInterrupt {
            mode: runinator_models::interrupt::InterruptMode::Fail
        }
    )));
}

#[test]
fn coordination_effect_carries_parameters_without_graph_node_references() {
    let mut mutex = node("mutex", WorkflowNodeKind::Mutex, Some("end"));
    mutex.parameters =
        serde_json::from_value(serde_json::json!({ "name": "sdlc-development" })).unwrap();
    mutex.timeout_seconds = Some(600);

    let mut instructions = Vec::new();
    lower_node(&mutex, &mut instructions).unwrap();

    let Some(PendingInstruction::Instruction(instruction)) = instructions.first() else {
        panic!("mutex must lower to a coordination effect");
    };
    let WorkflowInstruction::Effect {
        request: WorkflowEffectRequest::Coordination { kind, input },
    } = instruction.as_ref()
    else {
        panic!("mutex must lower to a coordination effect");
    };
    assert_eq!(kind, "mutex");
    assert_eq!(
        input,
        &runinator_models::json!({ "name": "sdlc-development", "timeout_seconds": 600 })
    );
    assert!(input.get("transitions").is_none());
}

#[test]
fn action_effect_freezes_dispatch_and_idempotency_policy() {
    let mut action = WorkflowAction {
        provider: "functions".into(),
        function: "invoke".into(),
        timeout_seconds: 45,
        configuration: serde_json::from_value(serde_json::json!({"input": "hello"})).unwrap(),
        mcp_enabled: false,
        tags: vec!["critical".into()],
        required_labels: BTreeMap::from([("runner".into(), "isolated".into())]),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: Some(Value::String("order-42".into())),
        package_binding: Some(PackageBinding {
            implementation: Default::default(),
            package_id: uuid::Uuid::nil(),
            package_name: "billing".into(),
            namespace: None,
            version_id: uuid::Uuid::nil(),
            version: 7,
            export_id: uuid::Uuid::nil(),
            export_name: "charge".into(),
            artifact_digest: "sha256:abc".into(),
            authoring_provider: None,
        }),
    };
    // Keep this construction intentionally explicit: the VM request must carry all policy
    // that used to be re-read from the graph at dispatch time.
    action.tags.push("billing".into());
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "policy".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("call")),
                WorkflowNode {
                    id: "call".into(),
                    kind: WorkflowNodeKind::Action,
                    action: Some(action),
                    retry: WorkflowRetry {
                        max_attempts: 3,
                        ..Default::default()
                    },
                    transitions: WorkflowTransitions {
                        next: Some(WorkflowNodeRef::new("end")),
                        ..Default::default()
                    },
                    ..node("unused", WorkflowNodeKind::Action, None)
                },
                node("end", WorkflowNodeKind::End, None),
            ],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };

    let module = compile_workflow_module(&definition).unwrap();
    let request = module
        .instructions
        .iter()
        .find_map(|instruction| match instruction {
            WorkflowInstruction::Effect {
                request:
                    WorkflowEffectRequest::Action {
                        provider,
                        function,
                        input,
                        timeout_seconds,
                        retry,
                        tags,
                        required_labels,
                        workspace_affinity,
                        idempotency_key,
                        package_binding,
                        ..
                    },
            } => Some((
                provider,
                function,
                input,
                timeout_seconds,
                retry,
                tags,
                required_labels,
                workspace_affinity,
                idempotency_key,
                package_binding,
            )),
            _ => None,
        })
        .expect("action node produces an effect");
    assert_eq!(request.0, "functions");
    assert_eq!(request.1, "invoke");
    assert_eq!(request.2.get("input"), Some(&Value::String("hello".into())));
    assert_eq!(*request.3, Some(45));
    assert_eq!(request.4.max_attempts, 3);
    assert_eq!(request.5, &vec!["critical", "billing"]);
    assert_eq!(
        request.6.get("runner").map(String::as_str),
        Some("isolated")
    );
    assert_eq!(request.7, &None);
    assert_eq!(request.8, &Some(Value::String("order-42".into())));
    assert_eq!(
        request
            .9
            .as_ref()
            .map(|binding| binding.call_path())
            .as_deref(),
        Some("packages.billing.charge")
    );
}

#[test]
fn switch_lowers_to_ordered_branch_instead_of_selector_payload() {
    let mut switch = node("switch", WorkflowNodeKind::Switch, None);
    switch.parameters = serde_json::from_value(serde_json::json!({
        "value": "kind",
        "cases": [{"equals": "approved", "target": {"$node": "end"}}],
        "default": {"$node": "fail"}
    }))
    .unwrap();
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "switch".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![
                node("start", WorkflowNodeKind::Start, Some("switch")),
                switch,
                node("end", WorkflowNodeKind::End, None),
                node("fail", WorkflowNodeKind::Fail, None),
            ],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };

    let module = compile_workflow_module(&definition).unwrap();
    assert!(
        module
            .instructions
            .iter()
            .any(|instruction| matches!(instruction, WorkflowInstruction::Branch { .. }))
    );
    assert!(
        !module
            .instructions
            .iter()
            .any(|instruction| matches!(instruction, WorkflowInstruction::Select { .. }))
    );
}

#[test]
fn compute_invocation_and_output_nodes_lower_without_json_placeholders() {
    let mut config = node("config", WorkflowNodeKind::Config, None);
    config.parameters = serde_json::from_value(serde_json::json!({"name": "renamed"})).unwrap();
    let mut transform = node("transform", WorkflowNodeKind::Transform, None);
    transform.parameters = serde_json::from_value(serde_json::json!({
        "bindings": {"total": {"$add": [1, 2]}}
    }))
    .unwrap();
    let mut assertion = node("assert", WorkflowNodeKind::Assert, None);
    assertion.parameters = serde_json::from_value(serde_json::json!({"assertions": []})).unwrap();
    let mut invocation = node("invoke", WorkflowNodeKind::Invocation, None);
    invocation.parameters = serde_json::from_value(serde_json::json!({
        "module": InvocationModule::new(InvocationProgram::new(vec![
            InvocationInstruction::Call {
                target: CallableTarget::Provider {
                    provider: "demo".into(),
                    function: "run".into(),
                },
                argc: 0,
                names: Vec::new(),
                policy: None,
            },
            InvocationInstruction::Return,
        ])),
        "timeout_seconds": 17
    }))
    .unwrap();
    let mut output_node = node("output", WorkflowNodeKind::Output, None);
    output_node.parameters = serde_json::from_value(serde_json::json!({
        "event_type": "published",
        "data": {"result": "ok"},
        "items": [{"name": "report", "source": {"id": "artifact-1"}}]
    }))
    .unwrap();

    for node in [&config, &transform, &assertion, &invocation] {
        let mut instructions = Vec::new();
        lower_node(node, &mut instructions).unwrap();
        assert!(matches!(
            instructions.first(),
            Some(PendingInstruction::Instruction(instruction))
                if matches!(instruction.as_ref(), WorkflowInstruction::Evaluate { .. })
        ));
    }

    let mut instructions = Vec::new();
    lower_node(&invocation, &mut instructions).unwrap();
    let PendingInstruction::Instruction(instruction) = &instructions[0] else {
        panic!("invocation must lower to evaluate");
    };
    let WorkflowInstruction::Evaluate { module } = instruction.as_ref() else {
        panic!("invocation must lower to evaluate");
    };
    assert!(matches!(
        module.entry.instructions.first(),
        Some(InvocationInstruction::Call {
                policy: Some(policy),
            ..
        }) if policy.timeout_seconds == Some(17)
    ));

    let mut instructions = Vec::new();
    lower_node(&output_node, &mut instructions).unwrap();
    assert!(matches!(
        instructions.as_slice(),
        [
            PendingInstruction::Instruction(evaluate),
            PendingInstruction::Instruction(output),
        ] if matches!(evaluate.as_ref(), WorkflowInstruction::Evaluate { .. })
    ));
    let PendingInstruction::Instruction(output) = &instructions[1] else {
        unreachable!("the assertion above proved this is an instruction");
    };
    let WorkflowInstruction::SetOutput {
        event_type: Some(event_type),
        artifacts,
    } = output.as_ref()
    else {
        panic!("output must lower to a set-output instruction");
    };
    assert_eq!(event_type, "published");
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].name, "report");

    // Exercise the public compiler as well: the Phase 4 node kinds must coexist in one
    // linear graph, keep their source-map ranges, and leave exactly one provider effect.
    let mut nodes = vec![config, transform, assertion, invocation, output_node];
    let ids = nodes.iter().map(|node| node.id.clone()).collect::<Vec<_>>();
    for (node, successor) in nodes.iter_mut().zip(ids.iter().skip(1)) {
        node.transitions.next = Some(WorkflowNodeRef::new(successor));
    }
    let mut action = node("action", WorkflowNodeKind::Action, Some("end"));
    action.action = Some(WorkflowAction {
        provider: "std".into(),
        function: "log".into(),
        timeout_seconds: 10,
        configuration: serde_json::from_value(serde_json::json!({"message": "done"})).unwrap(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    });
    nodes.last_mut().unwrap().transitions.next = Some(WorkflowNodeRef::new("action"));
    let mut graph_nodes = vec![node("start", WorkflowNodeKind::Start, Some("config"))];
    graph_nodes.extend(nodes);
    graph_nodes.push(action);
    graph_nodes.push(node("end", WorkflowNodeKind::End, None));
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "phase-four".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: graph_nodes,
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };
    let module = compile_workflow_module(&definition).unwrap();
    assert_eq!(
        module
            .instructions
            .iter()
            .filter(|instruction| matches!(instruction, WorkflowInstruction::Evaluate { .. }))
            .count(),
        5
    );
    assert_eq!(
        module
            .instructions
            .iter()
            .filter(|instruction| matches!(
                instruction,
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::Action { .. }
                }
            ))
            .count(),
        1
    );
    let decoded: WorkflowModule =
        serde_json::from_str(&serde_json::to_string(&module).unwrap()).unwrap();
    assert_eq!(decoded, module);
}

#[test]
fn parking_nodes_lower_to_typed_effects_without_coordination_placeholders() {
    let mut wait = node("wait", WorkflowNodeKind::Wait, None);
    wait.wait.seconds = Some(runinator_models::workflows::WorkflowWaitSeconds::Integer(5));

    let mut approval = node("approval", WorkflowNodeKind::Approval, None);
    approval.parameters = serde_json::from_value(serde_json::json!({
        "approval_type": "release",
        "prompt": "Ship this build?",
    }))
    .unwrap();

    let mut gate = node("gate", WorkflowNodeKind::Gate, None);
    gate.parameters = serde_json::from_value(serde_json::json!({
        "kind": "manual",
        "poll_interval": 15,
        "timeout": 90,
        "timeout_policy": "continue",
        "label": "production",
    }))
    .unwrap();

    let mut signal = node("signal", WorkflowNodeKind::Signal, None);
    signal.parameters = serde_json::from_value(serde_json::json!({
        "name": "release-ready",
        "correlation_key": {"$ref": "input.release_id"},
    }))
    .unwrap();

    let mut input = node("input", WorkflowNodeKind::Input, None);
    input.parameters = serde_json::from_value(serde_json::json!({"prompt": "Version"})).unwrap();

    let mut event = node("event", WorkflowNodeKind::EventSource, None);
    event.parameters = serde_json::from_value(serde_json::json!({
        "event_type": "build.finished",
        "filter": {"branch": "main"},
        "max": 1,
    }))
    .unwrap();

    let mut subflow = node("subflow", WorkflowNodeKind::Subflow, None);
    subflow.subflow.target = Some(runinator_models::artifacts::ArtifactRef::current(
        runinator_models::artifacts::ArtifactKind::Workflow,
        uuid::Uuid::nil(),
        None,
    ));
    subflow.subflow.subflow_type = WorkflowSubflowType::Wait;
    subflow.parameters = serde_json::from_value(serde_json::json!({"release": "42"})).unwrap();

    let mut await_run = node("await", WorkflowNodeKind::AwaitRun, None);
    await_run.parameters = serde_json::from_value(serde_json::json!({
        "workflow": "child",
        "key": "release-42",
        "mode": "any",
    }))
    .unwrap();

    let expected = [
        WorkflowNodeKind::Wait,
        WorkflowNodeKind::Approval,
        WorkflowNodeKind::Gate,
        WorkflowNodeKind::Signal,
        WorkflowNodeKind::Input,
        WorkflowNodeKind::EventSource,
        WorkflowNodeKind::Subflow,
        WorkflowNodeKind::AwaitRun,
    ];
    let nodes = [
        &wait, &approval, &gate, &signal, &input, &event, &subflow, &await_run,
    ];

    for (node, kind) in nodes.into_iter().zip(expected) {
        let mut instructions = Vec::new();
        lower_node(node, &mut instructions).unwrap();
        let Some(PendingInstruction::Instruction(instruction)) = instructions.first() else {
            panic!("{kind:?} must start with one parking effect");
        };
        let WorkflowInstruction::Effect { request } = instruction.as_ref() else {
            panic!("{kind:?} must start with one parking effect");
        };
        assert!(
            !matches!(request, WorkflowEffectRequest::Coordination { .. }),
            "{kind:?} must not fall back to an untyped coordination effect"
        );
        let correct_request = match (kind.clone(), request) {
            (WorkflowNodeKind::Wait, WorkflowEffectRequest::TimerDelay { seconds: 5 })
            | (WorkflowNodeKind::Approval, WorkflowEffectRequest::Approval { .. })
            | (WorkflowNodeKind::Gate, WorkflowEffectRequest::Gate { .. })
            | (WorkflowNodeKind::Signal, WorkflowEffectRequest::Signal { .. })
            | (WorkflowNodeKind::Input, WorkflowEffectRequest::Input { .. })
            | (WorkflowNodeKind::EventSource, WorkflowEffectRequest::EventWait { .. })
            | (WorkflowNodeKind::Subflow, WorkflowEffectRequest::ChildRun { wait: true, .. }) => {
                true
            }
            (WorkflowNodeKind::AwaitRun, WorkflowEffectRequest::AwaitRun { mode, .. }) => {
                mode == "any"
            }
            _ => false,
        };
        assert!(
            correct_request,
            "{kind:?} lowered to the wrong parking request"
        );
    }
}

#[test]
fn structured_control_nodes_lower_to_frames_not_selector_payloads() {
    let mut loop_node = node("loop", WorkflowNodeKind::Loop, Some("body"));
    loop_node.parameters = serde_json::from_value(serde_json::json!({"items": [1, 2]})).unwrap();
    loop_node.transitions.on_success = Some(WorkflowNodeRef::new("done"));
    loop_node.max_iterations = Some(5);
    let mut instructions = Vec::new();
    lower_node(&loop_node, &mut instructions).unwrap();
    assert!(matches!(instructions.as_slice(), [
        PendingInstruction::Instruction(instruction),
        PendingInstruction::BeginLoop { loop_key, max_iterations: Some(5), .. },
    ] if matches!(instruction.as_ref(), WorkflowInstruction::Evaluate { .. }) && loop_key == "loop"));

    let mut try_node = node("guard", WorkflowNodeKind::Try, Some("done"));
    try_node.parameters = serde_json::from_value(serde_json::json!({
        "body": {"$node": "body"}, "catch": {"$node": "catch"}, "finally": {"$node": "finally"}
    }))
    .unwrap();
    let mut instructions = Vec::new();
    lower_node(&try_node, &mut instructions).unwrap();
    assert!(
        matches!(instructions.first(), Some(PendingInstruction::BeginTry { try_key, .. }) if try_key == "guard")
    );
    assert!(matches!(
        instructions.get(1),
        Some(PendingInstruction::Jump(_))
    ));
    assert!(
        !instructions
            .iter()
            .any(|instruction| matches!(instruction, PendingInstruction::Select(..)))
    );

    let mut action_node = node("charge", WorkflowNodeKind::Action, None);
    action_node.action = Some(WorkflowAction {
        provider: "billing".into(),
        function: "charge".into(),
        timeout_seconds: 10,
        configuration: Default::default(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    });
    action_node.compensation = Some(WorkflowAction {
        provider: "billing".into(),
        function: "refund".into(),
        timeout_seconds: 10,
        configuration: Default::default(),
        mcp_enabled: false,
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        package_binding: None,
    });
    let mut instructions = Vec::new();
    lower_node(&action_node, &mut instructions).unwrap();
    assert!(matches!(
        instructions.get(3),
        Some(PendingInstruction::Instruction(instruction))
            if matches!(instruction.as_ref(), WorkflowInstruction::RegisterCompensation { compensation_key, .. } if compensation_key == "charge")
    ));
}

#[test]
fn reentry_guard_targets_the_first_real_node_instruction() {
    let mut start = node("start", WorkflowNodeKind::Start, Some("end"));
    start.reentry.enabled = true;
    start.reentry.max_visits = 2;
    let definition = WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "reentry".into(),
        key: None,
        namespace: None,
        org_id: None,
        version: Default::default(),
        enabled: true,
        input_type: Default::default(),
        definition: WorkflowGraph {
            start: Some("start".into()),
            nodes: vec![start, node("end", WorkflowNodeKind::End, None)],
            ..Default::default()
        },
        created_at: None,
        updated_at: None,
    };
    let module = compile_workflow_module(&definition).unwrap();
    assert!(matches!(
        module.instructions.get(2),
        Some(WorkflowInstruction::Reenter {
            target: 3,
            max_visits: 2,
            ..
        })
    ));
}

#[test]
fn concurrency_nodes_lower_to_explicit_vm_coordination_instructions() {
    let mut parallel = node("parallel", WorkflowNodeKind::Parallel, None);
    parallel.parameters =
        runinator_models::workflows::WorkflowObject::from_value(runinator_models::json!({
            "branches": [{ "$node": "left" }, { "$node": "right" }]
        }))
        .unwrap();
    let mut join = node("join", WorkflowNodeKind::Join, None);
    join.parameters =
        runinator_models::workflows::WorkflowObject::from_value(runinator_models::json!({
            "wait_for": [{ "$node": "left" }, { "$node": "right" }], "mode": "any"
        }))
        .unwrap();
    let mut race = node("race", WorkflowNodeKind::Race, None);
    race.parameters =
        runinator_models::workflows::WorkflowObject::from_value(runinator_models::json!({
            "branches": [{ "$node": "left" }, { "$node": "right" }], "winner": "all"
        }))
        .unwrap();
    let mut map = node("map", WorkflowNodeKind::Map, Some("done"));
    map.parameters =
        runinator_models::workflows::WorkflowObject::from_value(runinator_models::json!({
            "items": [1, 2], "target": { "$node": "work" }, "concurrency": 2
        }))
        .unwrap();

    let mut instructions = Vec::new();
    lower_node(&parallel, &mut instructions).unwrap();
    assert!(
        matches!(instructions.as_slice(), [PendingInstruction::Fork(_, key)] if key == "parallel")
    );
    instructions.clear();
    lower_node(&join, &mut instructions).unwrap();
    assert!(matches!(
        instructions.as_slice(),
        [PendingInstruction::Instruction(instruction)]
            if matches!(instruction.as_ref(), WorkflowInstruction::Join {
                expected: 2,
                mode: WorkflowBranchPolicy::Any,
                ..
            })
    ));
    instructions.clear();
    lower_node(&race, &mut instructions).unwrap();
    assert!(matches!(
        instructions.as_slice(),
        [PendingInstruction::Race {
            winner: WorkflowBranchPolicy::All,
            ..
        }]
    ));
    instructions.clear();
    lower_node(&map, &mut instructions).unwrap();
    assert!(matches!(
        instructions.get(1),
        Some(PendingInstruction::BeginMap { concurrency: 2, .. })
    ));
}

fn node(id: &str, kind: WorkflowNodeKind, next: Option<&str>) -> WorkflowNode {
    WorkflowNode {
        id: id.into(),
        kind,
        skipped: false,
        locked: false,
        action: None,
        parameters: Default::default(),
        wait: Default::default(),
        condition: Default::default(),
        transitions: WorkflowTransitions {
            next: next.map(WorkflowNodeRef::new),
            ..Default::default()
        },
        retry: Default::default(),
        timeout_seconds: None,
        max_iterations: None,
        subflow: Default::default(),
        reentry: Default::default(),
        compensation: None,
    }
}
