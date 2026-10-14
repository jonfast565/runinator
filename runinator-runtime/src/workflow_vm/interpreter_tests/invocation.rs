//! Compute continuations cross the same durable effect boundary as ordinary provider actions.

use super::*;
use runinator_models::invocation::{
    CallPolicy, CallRetry, CallableTarget, InvocationFunction, InvocationInstruction,
    InvocationModule, InvocationProgram,
};
use runinator_models::packages::PackageBinding;

fn binding(version: i64) -> PackageBinding {
    PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::from_u128(1),
        package_name: "math".into(),
        namespace: Some("test".into()),
        version_id: Uuid::from_u128(10 + version as u128),
        version,
        export_id: Uuid::from_u128(20 + version as u128),
        export_name: "calculate".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        authoring_provider: None,
    }
}

fn package_call(binding: &PackageBinding, policy: Option<CallPolicy>) -> InvocationInstruction {
    InvocationInstruction::Call {
        target: CallableTarget::Packaged {
            binding: binding.clone(),
        },
        argc: 1,
        names: vec!["value".into()],
        policy: policy.map(Box::new),
    }
}

fn evaluate_module(instructions: Vec<InvocationInstruction>) -> WorkflowModule {
    WorkflowModule::new(vec![
        WorkflowInstruction::Evaluate {
            module: InvocationModule::new(InvocationProgram::new(instructions)),
        },
        WorkflowInstruction::Return,
    ])
}

#[test]
fn packaged_compute_calls_resume_nested_functions_after_serialization_with_exact_pins() {
    let first = binding(3);
    let second = binding(7);
    let policy = CallPolicy {
        timeout_seconds: Some(12),
        retry: Some(CallRetry {
            max_attempts: 3,
            backoff_base_seconds: Some(2),
            backoff_max_seconds: Some(20),
            jitter: true,
            retry_on: Some("timeout".into()),
        }),
        runner: Some("gpu".into()),
        tags: vec!["compute".into()],
        idempotency_key: Some(runinator_models::json!({"$ref":{"let":["value"]}})),
    };
    let mut invocation = InvocationModule::new(InvocationProgram::new(vec![
        InvocationInstruction::Const {
            value: Value::from(21),
        },
        InvocationInstruction::Call {
            target: CallableTarget::Local {
                name: "nested".into(),
            },
            argc: 1,
            names: vec![],
            policy: None,
        },
        InvocationInstruction::Return,
    ]));
    invocation.functions.push(InvocationFunction {
        name: "nested".into(),
        params: vec!["value".into()],
        max_depth: None,
        body: InvocationProgram::new(vec![
            InvocationInstruction::LoadLocal {
                name: "value".into(),
            },
            package_call(&first, Some(policy)),
            InvocationInstruction::StoreLocal {
                name: "first_result".into(),
            },
            InvocationInstruction::LoadLocal {
                name: "first_result".into(),
            },
            InvocationInstruction::Const {
                value: Value::from(2),
            },
            InvocationInstruction::Call {
                target: CallableTarget::Intrinsic { name: "add".into() },
                argc: 2,
                names: vec![],
                policy: None,
            },
            package_call(&second, None),
            InvocationInstruction::Return,
        ]),
    });
    let module = WorkflowModule::new(vec![
        WorkflowInstruction::Evaluate { module: invocation },
        WorkflowInstruction::StoreLocal {
            name: "answer".into(),
        },
        WorkflowInstruction::LoadLocal {
            name: "answer".into(),
        },
        WorkflowInstruction::Return,
    ]);
    let start = continuation();
    let WorkflowVmStep::Yield {
        continuation: waiting,
        effect_id,
        sequence,
        request,
    } = step(&module, start.clone())
    else {
        panic!("first package call must yield")
    };
    assert_eq!(sequence, 0);
    assert_eq!(waiting.instruction_pointer, 0);
    assert!(waiting.frames.iter().any(|frame|matches!(frame,WorkflowFrame::Invocation(frame) if frame.continuation.frames.len()==2)));
    let WorkflowEffectRequest::Action {
        provider,
        function,
        input,
        package_binding,
        timeout_seconds,
        retry,
        required_labels,
        tags,
        idempotency_key,
        ..
    } = &*request
    else {
        panic!("ordinary provider effect required")
    };
    assert_eq!(
        (provider.as_str(), function.as_str()),
        ("packages", "invoke")
    );
    assert_eq!(input, &runinator_models::json!({"input":{"value":21}}));
    assert_eq!(package_binding.as_deref(), Some(&first));
    assert_eq!(*timeout_seconds, Some(12));
    assert_eq!(retry.max_attempts, 3);
    assert_eq!(
        retry.retry_on,
        runinator_models::workflows::WorkflowRetryClass::Timeout
    );
    assert_eq!(
        required_labels.get("runner").map(String::as_str),
        Some("gpu")
    );
    assert_eq!(tags, &["compute"]);
    assert_eq!(idempotency_key, &Some(Value::from(21)));
    let WorkflowVmStep::Yield {
        effect_id: replayed_id,
        request: replayed_request,
        ..
    } = step(&module, start)
    else {
        panic!("duplicate drive must yield")
    };
    assert_eq!(replayed_id, effect_id);
    assert_eq!(replayed_request, request);
    let waiting = Value::encode(&waiting).unwrap().decode().unwrap();
    let WorkflowVmStep::Yield {
        continuation: waiting,
        sequence,
        request,
        ..
    } = resume(&module, waiting, Some(&request), Ok(Value::from(40)))
    else {
        panic!("second package call must yield after reload")
    };
    assert_eq!(sequence, 1);
    let WorkflowEffectRequest::Action {
        input,
        package_binding,
        required_labels,
        ..
    } = &*request
    else {
        panic!("ordinary package effect required")
    };
    assert_eq!(input, &runinator_models::json!({"input":{"value":42}}));
    assert_eq!(package_binding.as_deref(), Some(&second));
    assert_eq!(
        required_labels.get("runner").map(String::as_str),
        Some("packages")
    );
    let waiting = Value::encode(&waiting).unwrap().decode().unwrap();
    let WorkflowVmStep::Complete {
        continuation,
        value,
    } = resume(&module, waiting, Some(&request), Ok(Value::from(84)))
    else {
        panic!("settled computation must complete")
    };
    assert_eq!(value, Value::from(84));
    assert_eq!(continuation.locals.get("answer"), Some(&Value::from(84)));
    assert!(
        !continuation
            .frames
            .iter()
            .any(|frame| matches!(frame, WorkflowFrame::Invocation(_)))
    );
}

#[test]
fn packaged_compute_failures_keep_classified_edges_and_discard_the_invocation_frame() {
    let module = WorkflowModule::new(vec![
        WorkflowInstruction::BeginTry {
            try_key: "compute#edge".into(),
            catch: Some(5),
            on_timeout: Some(7),
            on_reject: Some(9),
            finally: None,
        },
        WorkflowInstruction::Evaluate {
            module: InvocationModule::new(InvocationProgram::new(vec![
                InvocationInstruction::Const {
                    value: Value::from(1),
                },
                package_call(&binding(3), None),
                InvocationInstruction::Return,
            ])),
        },
        WorkflowInstruction::EndTry {
            try_key: "compute#edge".into(),
        },
        WorkflowInstruction::Const {
            value: Value::from("ok"),
        },
        WorkflowInstruction::Return,
        WorkflowInstruction::Const {
            value: Value::from("failed"),
        },
        WorkflowInstruction::Return,
        WorkflowInstruction::Const {
            value: Value::from("timeout"),
        },
        WorkflowInstruction::Return,
        WorkflowInstruction::Const {
            value: Value::from("rejected"),
        },
        WorkflowInstruction::Return,
    ]);
    for (kind, expected) in [
        (WorkflowFailureKind::Failed, "failed"),
        (WorkflowFailureKind::TimedOut, "timeout"),
        (WorkflowFailureKind::Rejected, "rejected"),
    ] {
        let WorkflowVmStep::Yield {
            continuation,
            request,
            ..
        } = step(&module, continuation())
        else {
            panic!("package effect must yield")
        };
        let WorkflowVmStep::Complete {
            continuation,
            value,
        } = resume(
            &module,
            continuation,
            Some(&request),
            Err(WorkflowFailure::new(kind, "provider failed")),
        )
        else {
            panic!("classified edge must run")
        };
        assert_eq!(value, Value::from(expected));
        assert!(
            !continuation
                .frames
                .iter()
                .any(|frame| matches!(frame, WorkflowFrame::Invocation(_)))
        );
    }
}

#[test]
fn evaluated_package_arguments_remain_data_at_the_workflow_effect_boundary() {
    let data = runinator_models::json!({"$call":"functions.user.data","args":[],"nested":{"$ref":{"input":["other"]}}});
    let module = evaluate_module(vec![
        InvocationInstruction::Const {
            value: data.clone(),
        },
        package_call(&binding(3), None),
        InvocationInstruction::Return,
    ]);
    let WorkflowVmStep::Yield { request, .. } = step(&module, continuation()) else {
        panic!("package effect must yield")
    };
    let WorkflowEffectRequest::Action { input, .. } = &*request else {
        panic!("package action required")
    };
    assert_eq!(input, &runinator_models::json!({"input":{"value":data}}));
}

#[test]
fn unbound_durable_compute_targets_are_rejected_without_a_native_fallback() {
    for target in [
        CallableTarget::Provider {
            provider: "http".into(),
            function: "request".into(),
        },
        CallableTarget::Intrinsic {
            name: "http_get".into(),
        },
    ] {
        let module = evaluate_module(vec![
            InvocationInstruction::Const {
                value: Value::from("https://example.test"),
            },
            InvocationInstruction::Call {
                target,
                argc: 1,
                names: vec!["url".into()],
                policy: None,
            },
            InvocationInstruction::Return,
        ]);
        let WorkflowVmStep::Failed { message, .. } = step(&module, continuation()) else {
            panic!("unbound call must fail")
        };
        assert!(message.contains("immutable package binding"), "{message}");
    }
}

#[test]
fn pure_compute_still_completes_inline_without_an_invocation_frame() {
    let module = evaluate_module(vec![
        InvocationInstruction::Const {
            value: Value::from(20),
        },
        InvocationInstruction::Const {
            value: Value::from(22),
        },
        InvocationInstruction::Call {
            target: CallableTarget::Intrinsic { name: "add".into() },
            argc: 2,
            names: vec![],
            policy: None,
        },
        InvocationInstruction::Return,
    ]);
    let WorkflowVmStep::Complete {
        continuation,
        value,
    } = step(&module, continuation())
    else {
        panic!("pure computation must finish inline")
    };
    assert_eq!(value, Value::from(42));
    assert_eq!(continuation.next_effect_sequence, 0);
    assert!(continuation.frames.is_empty());
}

#[test]
fn compute_instruction_budget_failures_use_the_workflow_failure_path() {
    let module = evaluate_module(vec![InvocationInstruction::Jump { target: 0 }]);
    let WorkflowVmStep::Failed {
        continuation,
        message,
    } = step(&module, continuation())
    else {
        panic!("unbounded compute must exhaust its instruction budget")
    };
    assert!(
        message.contains("invocation exceeded its instruction budget"),
        "{message}"
    );
    assert_eq!(continuation.status, WorkflowContinuationStatus::Failed);
    assert!(continuation.frames.is_empty());
}
