//! Validated workflow graph to versioned workflow bytecode lowering.

use std::collections::HashMap;

use runinator_compute::{
    CallableCatalog, WorkflowValidationError, assemble_module, parse_expression,
};
use runinator_models::{
    interrupt::InterruptSource,
    invocation::{InvocationInstruction, InvocationModule, InvocationProgram},
    value::Value,
    workflow_ast::{ComputeProgram, ComputeStmt},
    workflow_vm::{
        WorkflowBranchPolicy, WorkflowEffectRequest, WorkflowInstruction, WorkflowModule,
        WorkflowOutputArtifact, WorkflowSourceMapEntry, WorkflowVmBranch,
        WorkflowVmInterruptHandler,
    },
    workflows::{
        WorkflowDefinition, WorkflowNode, WorkflowNodeKind, WorkflowNodeRef, WorkflowSubflowType,
    },
};

use crate::node_kinds::graph_role;
use crate::{
    BranchPolicy, interrupt_declarations, parse_approval_parameters, parse_gate_parameters,
    parse_input_parameters, parse_join_parameters, parse_map_parameters, parse_parallel_parameters,
    parse_race_parameters, parse_signal_parameters, parse_switch_parameters, parse_try_parameters,
    parse_wait_parameters, target_slots, validate_workflow,
};

/// Compile a validated authoring graph into an immutable module with a mandatory graph source map.
pub fn compile_workflow_module(
    workflow: &WorkflowDefinition,
) -> Result<WorkflowModule, WorkflowValidationError> {
    let mut defaulted = workflow.clone();
    let workspace_default = workflow.definition.metadata.get("workspace").cloned();
    let checkpoint_binding = workspace_default
        .as_ref()
        .map(|_| {
            workflow
                .definition
                .metadata
                .pointer("/execution_packages/workspace.checkpoint")
                .ok_or_else(|| WorkflowValidationError::InvalidNodeParameters {
                    node: "workspace".into(),
                    message: "workspace checkpoint must be pinned to a code package".into(),
                })?
                .decode::<runinator_models::packages::PackageBinding>()
                .map_err(|error| WorkflowValidationError::InvalidNodeParameters {
                    node: "workspace".into(),
                    message: format!("invalid workspace checkpoint package: {error}"),
                })
        })
        .transpose()?;
    if let Some(workspace) = &workspace_default {
        for node in &mut defaulted.definition.nodes {
            for action in node.action.iter_mut().chain(node.compensation.iter_mut()) {
                if action.workspace_affinity.is_none() {
                    action.workspace_affinity =
                        Some(runinator_models::json!({ "$workspace_default": workspace }));
                }
            }
        }
    }
    let workflow = &defaulted;
    let (start, nodes) = validate_workflow(workflow)?;
    // Handlers are frozen into the module. An unknown or disabled source is dropped here rather
    // than at runtime, so an old binary reading a newer definition simply has fewer handlers
    // instead of failing the compile. Timer identity belongs to the declaration, not its target:
    // two intervals may deliberately share one handler region.
    let mut timer_index = 0usize;
    let declared_handlers: Vec<(InterruptSource, Option<String>, Option<i64>, Label)> =
        interrupt_declarations(workflow, &nodes)
            .into_iter()
            .filter(|declaration| declaration.enabled)
            .filter_map(|declaration| {
                let source = declaration.source()?;
                let timer_id = if source == InterruptSource::Timer {
                    let id = format!("timer:{timer_index}");
                    timer_index += 1;
                    Some(id)
                } else {
                    None
                };
                Some((
                    source,
                    timer_id,
                    declaration.interval_seconds,
                    Label::node(&declaration.handler),
                ))
            })
            .collect();
    let mut ordered = Vec::with_capacity(nodes.len());
    let start_node = nodes
        .iter()
        .find(|node| node.id == start)
        .expect("validation proved the start node exists");
    ordered.push(start_node);
    ordered.extend(nodes.iter().filter(|node| node.id != start));

    let mut blocks = Vec::with_capacity(ordered.len());
    for node in ordered {
        let mut instructions = vec![
            PendingInstruction::instruction(WorkflowInstruction::DebugBoundary {
                label: Some(node.id.clone()),
            }),
            PendingInstruction::instruction(WorkflowInstruction::EnterNode {
                node_id: node.id.clone(),
            }),
        ];
        if node.reentry.enabled {
            let max_visits = u64::try_from(node.reentry.max_visits).map_err(|_| {
                WorkflowValidationError::InvalidReentry(format!(
                    "node '{}' has a negative max_visits",
                    node.id
                ))
            })?;
            instructions.push(PendingInstruction::Reenter {
                reentry_key: node.id.clone(),
                // Re-entering a graph node must continue at its first real operation, after the
                // source-map entry marker and the guard itself.
                target: Label::node(&node.id),
                exhausted: node
                    .reentry
                    .on_exhausted
                    .as_ref()
                    .map(|target| Label::node(target.as_str())),
                max_visits,
            });
        }
        let interruptible = graph_role(&node.kind).interruptible;
        // the safe point an externally requested interrupt fires at. emitted only where one could
        // actually be serviced, so a non-interruptible node costs nothing.
        if interruptible && !declared_handlers.is_empty() {
            instructions.push(PendingInstruction::CheckInterrupt(
                declared_handlers.clone(),
            ));
        }
        let mut body = Vec::new();
        lower_node(node, &mut body)?;
        if node.kind == WorkflowNodeKind::End
            && let Some(workspace) = &workspace_default
        {
            body.insert(0, PendingInstruction::instruction(WorkflowInstruction::Effect {
                request: WorkflowEffectRequest::Action {
                    provider: runinator_models::packages::PACKAGES_PROVIDER.into(), function: runinator_models::packages::PACKAGES_INVOKE.into(),
                    input: runinator_models::json!({"input": {"value": {"$ref": {"let": ["__runinator_workspace_return"]}}}}),
                    timeout_seconds: Some(300), retry: Default::default(), tags: vec![], required_labels: [("runner".into(), runinator_models::packages::PACKAGES_RUNNER_LABEL.into())].into_iter().collect(),
                    workspace_affinity: Some(runinator_models::json!({"$workspace_default": workspace})), execution_profile: None, idempotency_key: None, package_binding: checkpoint_binding.clone().map(Box::new),
                }
            }));
            body.insert(1, PendingInstruction::instruction(WorkflowInstruction::Pop));
        }

        let guard = apply_failure_edges(node, &mut body);
        instructions.extend(body);
        let exit_offset = exit_offset(&instructions);
        blocks.push(BasicBlock {
            label: Label::node(&node.id),
            node_id: node.id.clone(),
            instructions,
            interruptible,
            exit_offset,
        });
        // one landing block per declared edge: it closes the node's guard frame before handing
        // control to the target, so a re-entered node opens a fresh guard instead of finding the
        // previous visit's.
        for (label, target) in guard {
            blocks.push(BasicBlock {
                label,
                node_id: node.id.clone(),
                instructions: vec![
                    PendingInstruction::instruction(WorkflowInstruction::EndTry {
                        try_key: guard_key(&node.id),
                    }),
                    PendingInstruction::Jump(target),
                ],
                interruptible: false,
                exit_offset: None,
            });
        }
    }

    // Lay out blocks before resolving target labels.  This two-pass shape makes forward edges,
    // backward edges, and future synthetic blocks use exactly the same fixup path.
    let mut starts = HashMap::new();
    let mut ranges = Vec::new();
    let mut instruction_count = 0;
    for block in &blocks {
        let begin = instruction_count;
        instruction_count += block.instructions.len();
        starts.insert(block.label.clone(), begin);
        ranges.push((
            begin,
            instruction_count,
            block.node_id.clone(),
            block.label.edge_slot().map(str::to_owned),
            block.interruptible,
            block.exit_offset.map(|offset| begin + offset),
        ));
    }

    let resolve = |label: &Label| {
        starts
            .get(label)
            .copied()
            .ok_or_else(|| WorkflowValidationError::MissingTransition {
                node: "compiler".into(),
                target: label.0.clone(),
            })
    };
    let resolve_handlers =
        |handlers: &[(InterruptSource, Option<String>, Option<i64>, Label)]| {
            handlers
                .iter()
                .map(|(source, timer_id, interval_seconds, label)| {
                    Ok(WorkflowVmInterruptHandler {
                        source: *source,
                        target: resolve(label)?,
                        timer_id: timer_id.clone(),
                        interval_seconds: *interval_seconds,
                    })
                })
                .collect::<Result<Vec<_>, WorkflowValidationError>>()
        };
    let mut instructions = Vec::with_capacity(instruction_count);
    for instruction in blocks.into_iter().flat_map(|block| block.instructions) {
        instructions.push(match instruction {
            PendingInstruction::Instruction(instruction) => *instruction,
            PendingInstruction::Jump(target) => WorkflowInstruction::Jump {
                target: resolve(&target)?,
            },
            PendingInstruction::Branch(branches, default) => WorkflowInstruction::Branch {
                branches: branches
                    .into_iter()
                    .map(|(condition, target)| {
                        Ok(WorkflowVmBranch {
                            condition,
                            target: resolve(&target)?,
                        })
                    })
                    .collect::<Result<Vec<_>, WorkflowValidationError>>()?,
                default: default.as_ref().map(resolve).transpose()?,
            },
            PendingInstruction::Select(kind, configuration, targets, default) => {
                WorkflowInstruction::Select {
                    kind,
                    configuration,
                    targets: targets
                        .iter()
                        .map(&resolve)
                        .collect::<Result<Vec<_>, _>>()?,
                    default: default.as_ref().map(resolve).transpose()?,
                }
            }
            PendingInstruction::Fork(targets, join_key) => WorkflowInstruction::Fork {
                targets: targets
                    .iter()
                    .map(&resolve)
                    .collect::<Result<Vec<_>, _>>()?,
                join_key,
            },
            PendingInstruction::BeginLoop {
                loop_key,
                body,
                exit,
                max_iterations,
            } => WorkflowInstruction::BeginLoop {
                loop_key,
                body: resolve(&body)?,
                exit: resolve(&exit)?,
                max_iterations,
            },
            PendingInstruction::CheckInterrupt(handlers) => WorkflowInstruction::CheckInterrupt {
                handlers: resolve_handlers(&handlers)?,
            },
            PendingInstruction::BeginTry {
                try_key,
                catch,
                on_timeout,
                on_reject,
                finally,
            } => WorkflowInstruction::BeginTry {
                try_key,
                catch: catch.as_ref().map(resolve).transpose()?,
                on_timeout: on_timeout.as_ref().map(resolve).transpose()?,
                on_reject: on_reject.as_ref().map(resolve).transpose()?,
                finally: finally.as_ref().map(resolve).transpose()?,
            },
            PendingInstruction::Race {
                targets,
                race_key,
                winner,
            } => WorkflowInstruction::Race {
                targets: targets
                    .iter()
                    .map(&resolve)
                    .collect::<Result<Vec<_>, _>>()?,
                race_key,
                winner,
            },
            PendingInstruction::BeginMap {
                map_key,
                body,
                exit,
                concurrency,
            } => WorkflowInstruction::BeginMap {
                map_key,
                body: resolve(&body)?,
                exit: resolve(&exit)?,
                concurrency,
            },
            PendingInstruction::Reenter {
                reentry_key,
                target,
                exhausted,
                max_visits,
            } => {
                WorkflowInstruction::Reenter {
                    reentry_key,
                    // The instruction itself treats this target as the continuation point after
                    // the debug boundary, node-entry marker, and guard. The symbolic label
                    // preserves graph validation and source-map ownership even though the offset
                    // is finalized by the VM.
                    target: resolve(&target)? + 3,
                    exhausted: exhausted.as_ref().map(resolve).transpose()?,
                    max_visits,
                }
            }
        });
    }
    let interrupt_handlers = resolve_handlers(&declared_handlers)?;
    Ok(WorkflowModule {
        version: runinator_models::workflow_vm::WORKFLOW_VM_VERSION,
        instructions,
        source_map: ranges
            .into_iter()
            .map(
                |(
                    instruction_start,
                    instruction_end,
                    node_id,
                    edge_label,
                    interruptible,
                    exit_instruction_pointer,
                )| WorkflowSourceMapEntry {
                    version: runinator_models::workflow_vm::WORKFLOW_SOURCE_MAP_VERSION,
                    instruction_start,
                    instruction_end,
                    node_id,
                    edge_label,
                    interruptible,
                    exit_instruction_pointer,
                },
            )
            .collect(),
        interrupt_handlers,
        workspace_affinity: workspace_default
            .map(|workspace| runinator_models::json!({"$workspace_default": workspace})),
    })
}

/// Where a block hands control on: the first instruction of its trailing exit sequence.
///
/// An interrupt handler answering `continue` jumps here, so it must be *before* the guard's
/// `EndTry` — landing on the jump alone would leave the node's failure-edge frame open.
fn exit_offset(instructions: &[PendingInstruction]) -> Option<usize> {
    let mut offset = instructions.len();
    if offset > 0 && matches!(instructions[offset - 1], PendingInstruction::Jump(_)) {
        offset -= 1;
    } else {
        return None;
    }
    if offset > 0
        && matches!(
            &instructions[offset - 1],
            PendingInstruction::Instruction(instruction)
                if matches!(instruction.as_ref(), WorkflowInstruction::EndTry { .. })
        )
    {
        offset -= 1;
    }
    Some(offset)
}

fn lower_node(
    node: &WorkflowNode,
    output: &mut Vec<PendingInstruction>,
) -> Result<(), WorkflowValidationError> {
    let configuration = || {
        serde_json::to_value(node)
            .map(Value::from)
            .unwrap_or(Value::Null)
    };
    let parameters = || node.parameters.clone().into();
    let next = || {
        node.transitions
            .on_success
            .as_ref()
            .or(node.transitions.next.as_ref())
            .map(WorkflowNodeRef::as_str)
            .map(str::to_owned)
    };
    let jump_next = |output: &mut Vec<PendingInstruction>| {
        if let Some(target) = next() {
            output.push(PendingInstruction::Jump(Label::node(&target)));
        }
    };

    match node.kind {
        WorkflowNodeKind::Start | WorkflowNodeKind::Interrupt => jump_next(output),
        WorkflowNodeKind::End => {
            output.push(PendingInstruction::instruction(WorkflowInstruction::Return))
        }
        WorkflowNodeKind::Fail => {
            output.push(PendingInstruction::instruction(WorkflowInstruction::Fail {
                message: node
                    .parameters
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("workflow failed")
                    .to_string(),
            }))
        }
        WorkflowNodeKind::Resume => {
            // terminates a handler region. it does not transition anywhere in this thread: the
            // handler continuation retires here and its mode is what moves the thread it froze.
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::ResumeInterrupt {
                    mode: node
                        .parameters
                        .get("mode")
                        .and_then(Value::as_str)
                        .and_then(|mode| mode.parse().ok())
                        .unwrap_or_default(),
                },
            ));
        }
        WorkflowNodeKind::Action => {
            let action = node
                .action
                .as_ref()
                .ok_or_else(|| WorkflowValidationError::MissingAction(node.id.clone()))?;
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: action_request(action, &node.retry),
                },
            ));
            // bind successful results explicitly; source maps remain a rendering projection.
            let output_slot = format!(
                "{}{id}",
                runinator_models::workflow_vm::WORKFLOW_NODE_OUTPUT_PREFIX,
                id = node.id,
            );
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::StoreLocal {
                    name: output_slot.clone(),
                },
            ));
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::LoadLocal { name: output_slot },
            ));
            if let Some(compensation) = &node.compensation {
                output.push(PendingInstruction::instruction(
                    WorkflowInstruction::RegisterCompensation {
                        compensation_key: node.id.clone(),
                        request: action_request(compensation, &node.retry),
                    },
                ));
            }
            jump_next(output);
        }
        WorkflowNodeKind::Wait => {
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::TimerDelay {
                        seconds: parse_wait_parameters(node).seconds,
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Approval => {
            let approval = parse_approval_parameters(node);
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::Approval {
                        // The approval type and metadata are intentionally embedded in the prompt
                        // envelope so the host never has to re-read the mutable authoring node.
                        prompt: serde_json::json!({
                            "approval_type": approval.approval_type,
                            "prompt": approval.prompt,
                            "metadata": approval.metadata,
                        })
                        .into(),
                        expires_at: None,
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Gate => {
            let gate = parse_gate_parameters(node);
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::Gate {
                        kind: gate.kind,
                        condition: gate.condition,
                        poll_interval_seconds: gate.poll_interval_seconds,
                        deadline_seconds: gate.deadline_seconds,
                        continue_on_timeout: matches!(
                            gate.timeout_policy,
                            crate::GateTimeoutPolicy::Continue
                        ),
                        label: gate.label,
                        metadata: gate.metadata,
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Signal => {
            let signal = parse_signal_parameters(node);
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::Signal {
                        key: signal.name,
                        filter: serde_json::to_value(signal.correlation_key)
                            .ok()
                            .map(Value::from),
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Input => {
            let input = parse_input_parameters(node);
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::Input {
                        prompt: input.prompt,
                        schema: node.parameters.clone().into(),
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Subflow => {
            let revision_pin = node
                .subflow
                .target
                .as_ref()
                .and_then(|reference| reference.revision_pin.as_ref());
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::ChildRun {
                        workflow_id: node.subflow.target_workflow_id().ok_or_else(|| {
                            WorkflowValidationError::MissingSubflowTarget(node.id.clone())
                        })?,
                        workflow_revision: revision_pin.map(|pin| pin.revision),
                        workflow_revision_digest: revision_pin.map(|pin| pin.digest.clone()),
                        input: node.parameters.clone().into(),
                        wait: matches!(node.subflow.subflow_type, WorkflowSubflowType::Wait),
                        reuse_open_run: node.subflow.reuse_open_run,
                        run_name: node.subflow.run_name.clone(),
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Invocation => {
            // Invocation already has a compiled compute module in authoring data.  Keep it as an
            // executable instruction; wrapping it in a coordination payload would force the host
            // back into the old invocation-call subsystem.
            let mut invocation = crate::parse_invocation_parameters(node)?;
            // Invocation calls inherit the node deadline unless their authored `with { timeout }
            // policy is more specific. Once it is written into the module, resuming an old run
            // cannot pick up a later edit to the node timeout.
            apply_invocation_timeout(
                &mut invocation.module,
                invocation.timeout_seconds.or(node.timeout_seconds),
            );
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Evaluate {
                    module: invocation.module,
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Audit => durable(node, "audit", parameters(), output, next()),
        WorkflowNodeKind::Checkpoint => durable(node, "checkpoint", parameters(), output, next()),
        WorkflowNodeKind::Mutex => {
            // The standard node timeout is the wait-to-acquire budget for a mutex. Coordination
            // effects otherwise carry only their resolved parameters, so freeze this graph-level
            // policy in the durable request explicitly.
            let mut input = parameters();
            if let (Some(timeout_seconds), Value::Object(parameters)) =
                (node.timeout_seconds, &mut input)
            {
                parameters.insert("timeout_seconds".into(), Value::from(timeout_seconds));
            }
            durable(node, "mutex", input, output, next())
        }
        WorkflowNodeKind::Throttle => durable(node, "throttle", parameters(), output, next()),
        WorkflowNodeKind::Cooldown => durable(node, "cooldown", parameters(), output, next()),
        WorkflowNodeKind::AwaitRun => {
            let workflow = node
                .parameters
                .get("workflow")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let key = node.parameters.get("key").cloned();
            let run_id = node.parameters.get("run_id").cloned();
            let mode = node
                .parameters
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .to_string();
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::AwaitRun {
                        workflow,
                        key,
                        run_id,
                        mode,
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Debounce => durable(node, "debounce", parameters(), output, next()),
        WorkflowNodeKind::Collect => durable(node, "collect", parameters(), output, next()),
        WorkflowNodeKind::Barrier => durable(node, "barrier", parameters(), output, next()),
        WorkflowNodeKind::CircuitBreaker => {
            durable(node, "circuit_breaker", parameters(), output, next())
        }
        WorkflowNodeKind::EventSource => {
            let event_type = node
                .parameters
                .get("event_type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let filter = node.parameters.get("filter").cloned();
            let max_events = node
                .parameters
                .get("max")
                .and_then(Value::as_i64)
                .and_then(|value| u64::try_from(value).ok())
                .filter(|value| *value > 0);
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Effect {
                    request: WorkflowEffectRequest::EventWait {
                        event_type,
                        filter,
                        max_events,
                    },
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Output => {
            // The output payload is a pure expression. Artifact publication and automation events
            // are host effects in a later phase; this instruction establishes the durable VM's
            // workflow output without retaining the old output-node dispatcher.
            let output_parameters = crate::parse_output_parameters(node)?;
            let data = serde_json::to_value(output_parameters.data)
                .map(Value::from)
                .unwrap_or(Value::Null);
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Evaluate {
                    module: expression_module(data)?,
                },
            ));
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::SetOutput {
                    event_type: output_parameters.event_type,
                    artifacts: output_parameters
                        .items
                        .into_iter()
                        .map(|item| {
                            let source = serde_json::to_value(item.source)
                                .map(Value::from)
                                .unwrap_or(Value::Null);
                            Ok(WorkflowOutputArtifact {
                                name: item.name,
                                source: expression_module(source)?,
                            })
                        })
                        .collect::<Result<Vec<_>, WorkflowValidationError>>()?,
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Config | WorkflowNodeKind::Assert | WorkflowNodeKind::Transform => {
            // These nodes are pure computations. Compile their JSON expression trees now, while
            // definitions are validated, rather than leaving a generic node payload for the host
            // to interpret at run time.
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Evaluate {
                    module: expression_module(node.parameters.clone().into())?,
                },
            ));
            jump_next(output);
        }
        WorkflowNodeKind::Condition => {
            let branches = node
                .transitions
                .branches
                .iter()
                .map(|branch| (branch.when.clone(), Label::node(branch.target.as_str())))
                .collect();
            output.push(PendingInstruction::Branch(
                branches,
                next().map(|target| Label::node(&target)),
            ));
        }
        WorkflowNodeKind::Switch => {
            // A switch is just an ordered collection of authoring conditions. Resolve its target
            // labels here so the VM executes the same branch opcode as a condition node instead
            // of retaining a reducer-era selector payload.
            let switch = parse_switch_parameters(node)?;
            output.push(PendingInstruction::Branch(
                switch
                    .cases
                    .into_iter()
                    .map(|case| (case.condition, Label::node(case.target.as_str())))
                    .collect(),
                switch
                    .default
                    .as_ref()
                    .map(|target| Label::node(target.as_str()))
                    .or_else(|| next().map(|target| Label::node(&target))),
            ));
        }
        WorkflowNodeKind::Loop => {
            let items = node.parameters.get("items").cloned().ok_or_else(|| {
                WorkflowValidationError::InvalidNodeParameters {
                    node: node.id.clone(),
                    message: "loop.items is required".into(),
                }
            })?;
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Evaluate {
                    module: expression_module(items)?,
                },
            ));
            let body = node.transitions.next.as_ref().ok_or_else(|| {
                WorkflowValidationError::MissingTransition {
                    node: node.id.clone(),
                    target: "next".into(),
                }
            })?;
            let exit = node
                .transitions
                .on_success
                .as_ref()
                .or(node.transitions.next.as_ref())
                .unwrap();
            output.push(PendingInstruction::BeginLoop {
                loop_key: node.id.clone(),
                body: Label::node(body.as_str()),
                exit: Label::node(exit.as_str()),
                max_iterations: node
                    .max_iterations
                    .and_then(|value| u64::try_from(value).ok()),
            });
        }
        WorkflowNodeKind::Try => {
            let params = parse_try_parameters(node)?;
            output.push(PendingInstruction::BeginTry {
                try_key: node.id.clone(),
                catch: params
                    .catch
                    .as_ref()
                    .map(|target| Label::node(target.as_str())),
                on_timeout: None,
                on_reject: None,
                finally: params
                    .finally
                    .as_ref()
                    .map(|target| Label::node(target.as_str())),
            });
            output.push(PendingInstruction::Jump(Label::node(params.body.as_str())));
            // A body/catch/finally returns to this node. On that second entry BeginTry consumes
            // the frame and routes here instead of starting a new protected region.
            if let Some(target) = next() {
                output.push(PendingInstruction::Jump(Label::node(&target)));
            } else {
                output.push(PendingInstruction::instruction(WorkflowInstruction::Return));
            }
        }
        WorkflowNodeKind::Toggle | WorkflowNodeKind::Percentage => {
            let mut default = next().map(|target| Label::node(&target));
            let targets = target_slots(node)?
                .into_iter()
                .filter_map(|slot| {
                    // `percentage.default` is a fallback target, not another weighted bucket.
                    // Keep it out of `targets` so the VM can continue to require one target per
                    // bucket; otherwise a graph with an authored default always fails that
                    // invariant before it can select anything.
                    if node.kind == WorkflowNodeKind::Percentage && slot.key == "default" {
                        default = Some(Label::node(slot.target.as_str()));
                        None
                    } else {
                        Some(Label::node(slot.target.as_str()))
                    }
                })
                .collect();
            output.push(PendingInstruction::Select(
                node.kind.clone(),
                configuration(),
                targets,
                default,
            ));
        }
        WorkflowNodeKind::Parallel => {
            let parallel = parse_parallel_parameters(node)?;
            output.push(PendingInstruction::Fork(
                parallel
                    .branches
                    .iter()
                    .map(|target| Label::node(target.as_str()))
                    .collect(),
                node.id.clone(),
            ));
        }
        WorkflowNodeKind::Join => {
            let join = parse_join_parameters(node)?;
            output.push(PendingInstruction::instruction(WorkflowInstruction::Join {
                join_key: node.id.clone(),
                expected: join.wait_for.len() as u64,
                mode: branch_policy(join.mode),
            }))
        }
        WorkflowNodeKind::Race => {
            let race = parse_race_parameters(node)?;
            // `Race` is distinct from a regular fork even though both create children: the
            // parent persists a race frame, which gives the later store transaction a durable
            // winner and a deterministic loser set to cancel.
            output.push(PendingInstruction::Race {
                targets: race
                    .branches
                    .iter()
                    .map(|target| Label::node(target.as_str()))
                    .collect(),
                race_key: node.id.clone(),
                winner: branch_policy(race.winner),
            });
        }
        WorkflowNodeKind::Map => {
            let map = parse_map_parameters(node)?;
            let items = node.parameters.get("items").cloned().ok_or_else(|| {
                WorkflowValidationError::InvalidNodeParameters {
                    node: node.id.clone(),
                    message: "map.items is required".into(),
                }
            })?;
            output.push(PendingInstruction::instruction(
                WorkflowInstruction::Evaluate {
                    module: expression_module(items)?,
                },
            ));
            let exit = next().ok_or_else(|| WorkflowValidationError::MissingTransition {
                node: node.id.clone(),
                target: "on_success".into(),
            })?;
            output.push(PendingInstruction::BeginMap {
                map_key: node.id.clone(),
                body: Label::node(map.target.as_str()),
                exit: Label::node(&exit),
                concurrency: map.concurrency.unwrap_or(1) as u64,
            });
        }
    }
    Ok(())
}

fn action_request(
    action: &runinator_models::workflows::WorkflowAction,
    retry: &runinator_models::workflows::WorkflowRetry,
) -> WorkflowEffectRequest {
    WorkflowEffectRequest::Action {
        provider: action.provider.clone(),
        function: action.function.clone(),
        input: serde_json::to_value(&action.configuration)
            .map(Value::from)
            .unwrap_or(Value::Null),
        timeout_seconds: Some(action.timeout_seconds),
        retry: retry.clone(),
        tags: action.tags.clone(),
        required_labels: action.required_labels.clone(),
        workspace_affinity: action.workspace_affinity.clone(),
        execution_profile: action.execution_profile.clone(),
        idempotency_key: action.idempotency_key.clone(),
        package_binding: action.package_binding.clone().map(Box::new),
    }
}

/// The try key for a node's compiled failure edges. Distinct from the `try` node's own key, which
/// is the bare node id, so a `try` node may also carry its own `on_failure` edge.
fn guard_key(node_id: &str) -> String {
    format!("{node_id}#edge")
}

/// Does this pending instruction hand control somewhere other than the next instruction?
fn transfers_control(instruction: &PendingInstruction) -> bool {
    match instruction {
        PendingInstruction::Instruction(instruction) => matches!(
            instruction.as_ref(),
            WorkflowInstruction::Jump { .. }
                | WorkflowInstruction::Return
                | WorkflowInstruction::Fail { .. }
                | WorkflowInstruction::Join { .. }
        ),
        PendingInstruction::Jump(_)
        | PendingInstruction::Branch(..)
        | PendingInstruction::Select(..)
        | PendingInstruction::Fork(..)
        | PendingInstruction::Race { .. }
        | PendingInstruction::BeginLoop { .. }
        | PendingInstruction::BeginMap { .. }
        | PendingInstruction::BeginTry { .. }
        | PendingInstruction::Reenter { .. } => true,
        PendingInstruction::CheckInterrupt(_) => false,
    }
}

/// Compile a node's `on_failure` / `on_timeout` / `on_reject` edges into a guard around its body,
/// and return the synthetic landing blocks the caller must emit.
///
/// Without this the edges are authored, validated, and decompiled but never executed: a failing
/// step would unwind to the enclosing `try` (or fail the run) rather than taking the edge the
/// author wrote. The guard is only applied to a node whose lowering falls through or ends in a
/// plain jump — a node that forks, branches, or loops has no single point at which the frame could
/// be closed, and those kinds carry no failure edge in the catalog.
fn apply_failure_edges(
    node: &WorkflowNode,
    body: &mut Vec<PendingInstruction>,
) -> Vec<(Label, Label)> {
    let edges = [
        ("on_failure", node.transitions.on_failure.as_ref()),
        ("on_timeout", node.transitions.on_timeout.as_ref()),
        ("on_reject", node.transitions.on_reject.as_ref()),
    ];
    if edges.iter().all(|(_, target)| target.is_none()) {
        return Vec::new();
    }
    // a `try` node is re-entered by its own body, catch, and finally blocks, and `BeginTry`
    // resolves that second entry by consuming the frame it finds. a guard wrapped around it would
    // be the frame consumed, so the node routes its own failures through `catch`/`finally`.
    if node.kind == WorkflowNodeKind::Try {
        return Vec::new();
    }
    let tail_position = body.iter().rposition(transfers_control);
    let insert_at = match tail_position {
        Some(position) if position + 1 == body.len() => {
            if !matches!(body[position], PendingInstruction::Jump(_)) {
                return Vec::new();
            }
            position
        }
        Some(_) => return Vec::new(),
        None => body.len(),
    };
    let landing = |slot: &str| Label::synthetic(&node.id, slot);
    let mut blocks = Vec::new();
    for (slot, target) in edges {
        if let Some(target) = target {
            blocks.push((landing(slot), Label::node(target.as_str())));
        }
    }
    body.insert(
        insert_at,
        PendingInstruction::instruction(WorkflowInstruction::EndTry {
            try_key: guard_key(&node.id),
        }),
    );
    body.insert(
        0,
        PendingInstruction::BeginTry {
            try_key: guard_key(&node.id),
            catch: node
                .transitions
                .on_failure
                .as_ref()
                .map(|_| landing("on_failure")),
            on_timeout: node
                .transitions
                .on_timeout
                .as_ref()
                .map(|_| landing("on_timeout")),
            on_reject: node
                .transitions
                .on_reject
                .as_ref()
                .map(|_| landing("on_reject")),
            finally: None,
        },
    );
    blocks
}

/// Turn the JSON expression tree carried by a pure graph node into invocation bytecode.  The
/// builtin catalog includes the compiler-only operator intrinsics used by `assemble_module`; any
/// provider call remains a typed durable call in the invocation module rather than an untyped JSON
/// callback.
fn expression_module(
    value: Value,
) -> Result<runinator_models::invocation::InvocationModule, WorkflowValidationError> {
    let expression = parse_expression(&value)?;
    assemble_module(
        &ComputeProgram(vec![ComputeStmt::Return(expression)]),
        &[],
        &CallableCatalog::builtin(),
    )
}

fn branch_policy(policy: BranchPolicy) -> WorkflowBranchPolicy {
    match policy {
        BranchPolicy::All => WorkflowBranchPolicy::All,
        BranchPolicy::Any => WorkflowBranchPolicy::Any,
        BranchPolicy::FirstSuccess => WorkflowBranchPolicy::FirstSuccess,
    }
}

fn apply_invocation_timeout(module: &mut InvocationModule, timeout_seconds: Option<i64>) {
    let Some(timeout_seconds) = timeout_seconds.filter(|timeout| *timeout > 0) else {
        return;
    };
    apply_program_timeout(&mut module.entry, timeout_seconds);
    for function in &mut module.functions {
        apply_program_timeout(&mut function.body, timeout_seconds);
    }
}

fn apply_program_timeout(program: &mut InvocationProgram, timeout_seconds: i64) {
    for instruction in &mut program.instructions {
        match instruction {
            InvocationInstruction::Call { policy, .. } => {
                policy
                    .get_or_insert_default()
                    .timeout_seconds
                    .get_or_insert(timeout_seconds);
            }
            InvocationInstruction::Closure { body, .. } => {
                apply_program_timeout(body, timeout_seconds);
            }
            _ => {}
        }
    }
}

fn durable(
    node: &WorkflowNode,
    kind: &str,
    input: Value,
    output: &mut Vec<PendingInstruction>,
    next: Option<String>,
) {
    output.push(PendingInstruction::instruction(
        WorkflowInstruction::Effect {
            request: WorkflowEffectRequest::Coordination {
                kind: kind.to_string(),
                input,
            },
        },
    ));
    if let Some(next) = next {
        output.push(PendingInstruction::Jump(Label::node(&next)));
    } else if !matches!(node.kind, WorkflowNodeKind::End | WorkflowNodeKind::Fail) {
        output.push(PendingInstruction::instruction(WorkflowInstruction::Return));
    }
}

#[cfg(test)]
#[path = "compiler_tests.rs"]
mod compiler_tests;

mod label;
use label::Label;

mod basic_block;
use basic_block::BasicBlock;

mod pending_instruction;
use pending_instruction::PendingInstruction;
