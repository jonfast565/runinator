use crate::{
    ActionTarget, AgentDirectiveKind, ControlAction, ControlCommand, ControlKind, EffectCommand,
    EffectExecutor, EffectResult, EffectResultKind, GossipMessage, UiEvent, UiEventKind,
    WakeCommand, WebServiceAnnouncement, WireCodec, WsIngressCommand,
};
use chrono::Utc;
use runinator_models::{
    ai_usage::{AiTokenUsage, AiUsage},
    json,
    server_settings::WakerSettings,
};
use uuid::Uuid;

#[test]
fn wake_command_round_trips_with_json_and_carries_its_effect_result() {
    let effect_id = Uuid::now_v7();
    let workflow_run_id = Uuid::now_v7();
    let due_at = Utc::now();
    let command = WakeCommand::new(
        due_at,
        EffectResult {
            workspace_commit: None,
            version: crate::WORKFLOW_EFFECT_PROTOCOL_VERSION,
            event_id: Uuid::now_v7(),
            effect_id,
            workflow_run_id,
            continuation_id: Uuid::now_v7(),
            attempt: 0,
            ai_usage: None,
            kind: EffectResultKind::Status {
                status: runinator_models::workflow_vm::WorkflowEffectStatus::Succeeded,
                output: None,
                message: None,
            },
            timestamp: due_at,
            trace_id: Uuid::now_v7(),
            notification_delivery_id: None,
        },
        Uuid::now_v7(),
    );
    let encoded = command.to_wire().unwrap();
    let decoded = WakeCommand::from_wire(&encoded).unwrap();

    assert_eq!(decoded.effect_id(), Some(effect_id));
    assert_eq!(decoded.workflow_run_id(), Some(workflow_run_id));
    assert_eq!(decoded.dedupe_key(), format!("{effect_id}:0"));
}

#[test]
fn wake_command_round_trips_server_managed_waker_settings() {
    let due_at = Utc::now();
    let settings = WakerSettings {
        max_concurrent_wakes: 48,
        max_wake_sleep_seconds: 12,
    };
    let command = WakeCommand::new(
        due_at,
        EffectResult {
            workspace_commit: None,
            version: crate::WORKFLOW_EFFECT_PROTOCOL_VERSION,
            event_id: Uuid::now_v7(),
            effect_id: Uuid::now_v7(),
            workflow_run_id: Uuid::now_v7(),
            continuation_id: Uuid::now_v7(),
            attempt: 0,
            ai_usage: None,
            kind: EffectResultKind::Status {
                status: runinator_models::workflow_vm::WorkflowEffectStatus::Succeeded,
                output: None,
                message: None,
            },
            timestamp: due_at,
            trace_id: Uuid::now_v7(),
            notification_delivery_id: None,
        },
        Uuid::now_v7(),
    )
    .with_waker_settings(settings.clone());

    let decoded = WakeCommand::from_wire(&command.to_wire().unwrap()).unwrap();
    assert_eq!(decoded.waker_settings(), Some(&settings));

    let mut older = serde_json::to_value(command).unwrap();
    older.as_object_mut().unwrap().remove("waker_settings");
    let older: WakeCommand = serde_json::from_value(older).unwrap();
    assert_eq!(older.waker_settings(), None);
}

#[test]
fn unknown_agent_directive_types_deserialize_as_unsupported_candidates() {
    let kind: AgentDirectiveKind =
        serde_json::from_str(r#"{ "type": "future_operation", "new_field": true }"#).unwrap();
    assert!(matches!(kind, AgentDirectiveKind::Unknown));
}

#[test]
fn ws_ingress_command_round_trips_and_dedupes_per_kind() {
    let workflow_run_id = Uuid::now_v7();
    let effect_id = Uuid::now_v7();
    let result = EffectResult {
        workspace_commit: None,
        version: crate::WORKFLOW_EFFECT_PROTOCOL_VERSION,
        event_id: Uuid::now_v7(),
        effect_id,
        workflow_run_id,
        continuation_id: Uuid::now_v7(),
        attempt: 2,
        ai_usage: None,
        kind: EffectResultKind::Status {
            status: runinator_models::workflow_vm::WorkflowEffectStatus::Succeeded,
            output: None,
            message: None,
        },
        timestamp: chrono::Utc::now(),
        trace_id: Uuid::now_v7(),
        notification_delivery_id: None,
    };
    let settle = WsIngressCommand::settle_effect(result.clone(), Uuid::now_v7());
    let decoded = WsIngressCommand::from_wire(&settle.to_wire().unwrap()).unwrap();
    assert!(matches!(
        decoded,
        WsIngressCommand::SettleEffect { result, .. } if result.effect_id == effect_id
    ));
    assert_eq!(settle.dedupe_key(), format!("settle:{effect_id}:2"));

    let control = WsIngressCommand::control(workflow_run_id, ControlKind::Cancel);
    assert_eq!(
        control.dedupe_key(),
        format!("control:{workflow_run_id}:Cancel")
    );
}

#[test]
fn wake_command_dedupes_per_effect_attempt_and_carries_its_result() {
    let effect_id = Uuid::now_v7();
    let due_at = chrono::Utc::now() + chrono::Duration::seconds(30);
    let result = EffectResult {
        workspace_commit: None,
        version: crate::WORKFLOW_EFFECT_PROTOCOL_VERSION,
        event_id: Uuid::now_v7(),
        effect_id,
        workflow_run_id: Uuid::now_v7(),
        continuation_id: Uuid::now_v7(),
        attempt: 0,
        ai_usage: None,
        kind: EffectResultKind::Status {
            status: runinator_models::workflow_vm::WorkflowEffectStatus::Succeeded,
            output: None,
            message: None,
        },
        timestamp: due_at,
        trace_id: Uuid::now_v7(),
        notification_delivery_id: None,
    };
    let wake = WakeCommand::new(due_at, result, Uuid::now_v7());

    assert_eq!(wake.effect_id(), Some(effect_id));
    assert_eq!(wake.dedupe_key(), format!("{effect_id}:0"));
    // a retried attempt must arm its own timer rather than collide with the one it replaced.
    let mut retried = wake.clone();
    let WakeCommand::Effect { result, .. } = &mut retried else {
        panic!("expected effect wake");
    };
    result.attempt = 1;
    assert_ne!(wake.dedupe_key(), retried.dedupe_key());
}

#[test]
fn orchestration_wakes_round_trip_without_effect_semantics() {
    let binding_id = Uuid::now_v7();
    let due_at = chrono::Utc::now() + chrono::Duration::seconds(30);
    let wake =
        WakeCommand::orchestration_intent(due_at, binding_id, "scope_changed", Uuid::now_v7());
    let decoded = WakeCommand::from_wire(&wake.to_wire().unwrap()).unwrap();
    let WakeCommand::OrchestrationIntent { wake: intent, .. } = &decoded else {
        panic!("expected orchestration intent wake");
    };
    assert_eq!(intent.binding_id, binding_id);
    assert_eq!(intent.intent, "scope_changed");
    assert_eq!(decoded.dedupe_key(), wake.dedupe_key());

    let ingress = WsIngressCommand::orchestration_intent(
        intent.clone(),
        decoded.due_at(),
        decoded.trace_id(),
    );
    let round_trip = WsIngressCommand::from_wire(&ingress.to_wire().unwrap()).unwrap();
    assert_eq!(round_trip.dedupe_key(), ingress.dedupe_key());
    assert!(matches!(
        round_trip,
        WsIngressCommand::OrchestrationIntent { wake, .. }
            if wake.binding_id == binding_id && wake.intent == "scope_changed"
    ));
}

#[test]
fn control_command_round_trips_its_required_effect_and_target() {
    let workflow_run_id = Uuid::now_v7();
    let replica_id = Uuid::now_v7();
    let effect_id = Uuid::now_v7();
    let command = ControlCommand::for_effect(workflow_run_id, effect_id, ControlAction::Cancel)
        .targeting_replica(replica_id);
    let decoded = ControlCommand::from_wire(&command.to_wire().unwrap()).unwrap();
    assert_eq!(decoded.target, ActionTarget::Replica { replica_id });

    assert_eq!(decoded.effect_id, effect_id);

    let legacy = format!(r#"{{"workflow_run_id":"{workflow_run_id}","kind":"cancel"}}"#);
    assert!(serde_json::from_str::<ControlCommand>(&legacy).is_err());
}

#[test]
fn terminal_control_round_trips_with_effect_and_replica_routing() {
    use runinator_models::runs::ProviderTerminalControl;

    let workflow_run_id = Uuid::now_v7();
    let effect_id = Uuid::now_v7();
    let replica_id = Uuid::now_v7();
    let command = ControlCommand::for_terminal(
        workflow_run_id,
        effect_id,
        ProviderTerminalControl::Input {
            data: "hello\r".into(),
        },
    )
    .targeting_replica(replica_id);
    let decoded = ControlCommand::from_wire(&command.to_wire().unwrap()).unwrap();

    assert_eq!(decoded.action.kind(), ControlKind::Terminal);
    assert_eq!(decoded.effect_id, effect_id);
    assert_eq!(decoded.target, ActionTarget::Replica { replica_id });
    assert!(matches!(
        decoded.action,
        ControlAction::Terminal {
            control: runinator_models::runs::ProviderTerminalControl::Input { ref data }
        } if data == "hello\r"
    ));
}

#[test]
fn effect_results_round_trip_with_json() {
    let command = EffectCommand {
        version: runinator_models::workflow_vm::WORKFLOW_EFFECT_PROTOCOL_VERSION,
        command_id: Uuid::now_v7(),
        effect_id: Uuid::now_v7(),
        workflow_run_id: Uuid::now_v7(),
        continuation_id: Uuid::now_v7(),
        attempt: 1,
        request: runinator_models::workflow_vm::WorkflowEffectRequest::Timer { due_at: 1 },
        executor: EffectExecutor::Provider,
        target: Default::default(),
        trace_id: Uuid::nil(),
        trace_context: Default::default(),
        idempotency_key: "effect-key".into(),
        notification_delivery_id: None,
    };
    let mut result = EffectResult::status(
        &command,
        runinator_models::workflow_vm::WorkflowEffectStatus::Succeeded,
        Some(json!({"ok": true})),
        None,
    );
    result.ai_usage = Some(AiUsage {
        provider: "openai".into(),
        model: "gpt-test".into(),
        tokens: AiTokenUsage {
            input_tokens: 12,
            output_tokens: 4,
            reasoning_tokens: 2,
            ..Default::default()
        },
        provider_cost_microusd: Some(99),
    });

    let encoded = result.to_wire().unwrap();
    let decoded = EffectResult::from_wire(&encoded).unwrap();

    assert_eq!(decoded.effect_id, command.effect_id);
    assert_eq!(decoded.continuation_id, command.continuation_id);
    assert_eq!(decoded.attempt, 1);
    assert_eq!(
        decoded.ai_usage.as_ref().unwrap().tokens.reasoning_tokens,
        2
    );
    match decoded.kind {
        EffectResultKind::Status { status, output, .. } => {
            assert_eq!(
                status,
                runinator_models::workflow_vm::WorkflowEffectStatus::Succeeded
            );
            assert_eq!(output, Some(json!({"ok": true})));
        }
        _ => panic!("expected status result"),
    }

    // a message from an unknown future protocol version decodes, then fails the version gate
    // rather than being silently applied.
    let mut future = serde_json::to_value(&result).unwrap();
    future.as_object_mut().unwrap().insert(
        "version".into(),
        serde_json::Value::from(
            runinator_models::workflow_vm::WORKFLOW_EFFECT_PROTOCOL_VERSION + 1,
        ),
    );
    let decoded: EffectResult = serde_json::from_value(future).unwrap();
    assert!(!decoded.is_supported());

    let mut legacy = serde_json::to_value(&result).unwrap();
    legacy.as_object_mut().unwrap().remove("ai_usage");
    let legacy: EffectResult = serde_json::from_value(legacy).unwrap();
    assert!(legacy.ai_usage.is_none());
}

#[test]
fn terminal_interaction_results_round_trip_with_json() {
    let result = EffectResult {
        workspace_commit: None,
        version: runinator_models::workflow_vm::WORKFLOW_EFFECT_PROTOCOL_VERSION,
        event_id: Uuid::now_v7(),
        effect_id: Uuid::now_v7(),
        workflow_run_id: Uuid::now_v7(),
        continuation_id: Uuid::now_v7(),
        attempt: 2,
        ai_usage: None,
        kind: EffectResultKind::TerminalInteraction {
            interaction: runinator_models::runs::TerminalInteraction {
                sequence: 7,
                request_id: "otp".into(),
                state: runinator_models::runs::TerminalInteractionState::InputRequired,
                prompt: Some("One-time code".into()),
            },
        },
        timestamp: chrono::Utc::now(),
        trace_id: Uuid::now_v7(),
        notification_delivery_id: None,
    };
    let decoded = EffectResult::from_wire(&result.to_wire().unwrap()).unwrap();
    assert!(matches!(
        decoded.kind,
        EffectResultKind::TerminalInteraction { interaction }
            if interaction.sequence == 7 && interaction.request_id == "otp"
    ));
}

#[test]
fn ui_event_round_trips_its_required_scope() {
    let run_id = Uuid::now_v7();
    let org_id = Uuid::now_v7();
    let scoped = UiEvent::for_org(org_id, UiEventKind::WorkflowRunChanged { run_id });
    let value = serde_json::to_value(&scoped).unwrap();
    assert_eq!(value["type"], "workflow_run_changed");
    assert_eq!(value["run_id"], run_id.to_string());
    assert_eq!(value["scope"]["kind"], "organization");
    assert_eq!(value["scope"]["id"], org_id.to_string());

    let decoded: UiEvent = serde_json::from_value(value).unwrap();
    assert_eq!(
        decoded.scope,
        runinator_models::rbac::ScopeRef::new(
            runinator_models::rbac::ScopeKind::Organization,
            Some(org_id)
        )
        .unwrap()
    );
    assert!(matches!(
        decoded.kind,
        UiEventKind::WorkflowRunChanged { run_id: id } if id == run_id
    ));

    let legacy = r#"{"type":"workflows_changed"}"#.to_string();
    assert!(serde_json::from_str::<UiEvent>(&legacy).is_err());
}

#[test]
fn orchestration_ui_events_keep_target_identifiers() {
    let orchestration_id = Uuid::now_v7();
    let operation_id = Uuid::now_v7();
    let adapter_id = Uuid::now_v7();
    let events = [
        UiEventKind::OrchestrationChanged { orchestration_id },
        UiEventKind::ExternalOperationChanged {
            operation_id,
            orchestration_id,
        },
        UiEventKind::AdapterChanged { adapter_id },
    ];

    let values = events
        .into_iter()
        .map(|kind| serde_json::to_value(UiEvent::global(kind)).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(values[0]["type"], "orchestration_changed");
    assert_eq!(values[0]["orchestration_id"], orchestration_id.to_string());
    assert_eq!(values[1]["type"], "external_operation_changed");
    assert_eq!(values[1]["operation_id"], operation_id.to_string());
    assert_eq!(values[2]["type"], "adapter_changed");
    assert_eq!(values[2]["adapter_id"], adapter_id.to_string());
}

#[test]
fn incomplete_web_service_announcements_are_rejected() {
    let service_id = Uuid::now_v7();
    let raw = format!(
        r#"{{"service_id":"{service_id}","address":"127.0.0.1","port":8080,"last_heartbeat":"{}"}}"#,
        Utc::now().to_rfc3339()
    );
    assert!(serde_json::from_str::<WebServiceAnnouncement>(&raw).is_err());
}

#[tokio::test]
async fn discovery_selects_only_the_token_bound_cluster() {
    let discovery = crate::discovery::WebServiceDiscovery::new();
    let expected_cluster = Uuid::now_v7();
    for (cluster_id, address) in [
        (Uuid::now_v7(), "attacker.local"),
        (expected_cluster, "trusted.local"),
    ] {
        discovery
            .register(WebServiceAnnouncement {
                service_id: Uuid::now_v7(),
                address: address.into(),
                port: 8443,
                base_path: Some("/api/".into()),
                scheme: "https".into(),
                relay_path: "/relay".into(),
                cluster_id,
                enrollment_enabled: true,
                spki_pin: None,
                version: "1.0.0".into(),
                last_heartbeat: Utc::now(),
            })
            .await;
    }
    let selected = discovery
        .current_service_for_cluster(expected_cluster)
        .await
        .unwrap();
    assert_eq!(selected.address, "trusted.local");
    assert_eq!(
        crate::discovery::web_service_base_url(&selected),
        "https://trusted.local:8443/api/"
    );
}

#[tokio::test]
async fn virtual_udp_broadcast_drives_the_real_discovery_listener() {
    use std::net::{Ipv4Addr, SocketAddr};

    let net = crate::discovery::VirtualNet::default();
    let listener_socket = net.bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 5000)));
    let sender = net.bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 5001)));
    let discovery = crate::discovery::spawn_web_service_listener_with_socket(listener_socket);
    let cluster_id = Uuid::now_v7();
    let message = GossipMessage::WebService {
        service: WebServiceAnnouncement {
            service_id: Uuid::now_v7(),
            address: "lan-cluster.local".into(),
            port: 8443,
            base_path: Some("/".into()),
            scheme: "https".into(),
            relay_path: "/ws/agent".into(),
            cluster_id,
            enrollment_enabled: true,
            spki_pin: None,
            version: "1.0.0".into(),
            last_heartbeat: Utc::now(),
        },
    };
    crate::discovery::broadcast_gossip_message(
        sender.as_ref(),
        &message,
        &["255.255.255.255:5000".into()],
    )
    .await;
    let url = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        discovery.wait_for_cluster_url(cluster_id),
    )
    .await
    .unwrap();
    assert_eq!(url, "https://lan-cluster.local:8443/");
}

#[test]
fn execution_profile_events_round_trip_with_owner_scope_and_no_credentials() {
    let org_id = Uuid::now_v7();
    let event = UiEvent::for_org(org_id, UiEventKind::ExecutionProfilesChanged);
    let value = serde_json::to_value(event).unwrap();
    assert_eq!(value["type"], "execution_profiles_changed");
    assert_eq!(value["scope"]["id"], org_id.to_string());
    let decoded: UiEvent = serde_json::from_value(value).unwrap();
    assert_eq!(
        decoded.scope,
        runinator_models::rbac::ScopeRef::new(
            runinator_models::rbac::ScopeKind::Organization,
            Some(org_id)
        )
        .unwrap()
    );
    assert!(matches!(
        decoded.kind,
        UiEventKind::ExecutionProfilesChanged
    ));
}

mod effect_protocol_tests {
    use crate::*;
    use runinator_models::workflow_vm::WorkflowEffectRequest;

    #[test]
    fn status_result_preserves_effect_and_continuation_correlation() {
        let command = EffectCommand {
            version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            command_id: Uuid::now_v7(),
            effect_id: Uuid::now_v7(),
            workflow_run_id: Uuid::now_v7(),
            continuation_id: Uuid::now_v7(),
            attempt: 3,
            request: WorkflowEffectRequest::Timer { due_at: 1 },
            executor: EffectExecutor::Infrastructure,
            target: ActionTarget::Any,
            trace_id: Uuid::now_v7(),
            trace_context: std::collections::HashMap::new(),
            idempotency_key: "effect-key".into(),
            notification_delivery_id: None,
        };
        let result = EffectResult::status(
            &command,
            WorkflowEffectStatus::Succeeded,
            Some(Value::String("ok".into())),
            None,
        );
        assert_eq!(result.effect_id, command.effect_id);
        assert_eq!(result.continuation_id, command.continuation_id);
        assert_eq!(result.attempt, command.attempt);
        assert!(command.is_supported());
        assert!(result.is_supported());
    }

    #[test]
    fn incompatible_effect_protocol_is_rejected_before_handling() {
        let raw = format!(
            r#"{{"version":{},"command_id":"00000000-0000-0000-0000-000000000000","effect_id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","continuation_id":"00000000-0000-0000-0000-000000000000","attempt":0,"request":{{"type":"timer","due_at":1}},"executor":"infrastructure","target":{{"kind":"any"}},"trace_id":"00000000-0000-0000-0000-000000000000","trace_context":{{}},"idempotency_key":"x"}}"#,
            WORKFLOW_EFFECT_PROTOCOL_VERSION + 1
        );
        let command: EffectCommand = serde_json::from_str(&raw).unwrap();
        assert!(!command.is_supported());
        assert_eq!(
            command.ensure_supported().unwrap_err().actual,
            WORKFLOW_EFFECT_PROTOCOL_VERSION + 1
        );
    }

    #[test]
    fn effect_command_has_a_pinned_json_shape() {
        let command = EffectCommand {
            version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            command_id: Uuid::nil(),
            effect_id: Uuid::nil(),
            workflow_run_id: Uuid::nil(),
            continuation_id: Uuid::nil(),
            attempt: 0,
            request: WorkflowEffectRequest::Timer { due_at: 1 },
            executor: EffectExecutor::Infrastructure,
            target: ActionTarget::Any,
            trace_id: Uuid::nil(),
            trace_context: std::collections::HashMap::new(),
            idempotency_key: "key".into(),
            notification_delivery_id: None,
        };
        assert_eq!(
            serde_json::to_string(&command).unwrap(),
            r#"{"version":1,"command_id":"00000000-0000-0000-0000-000000000000","effect_id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","continuation_id":"00000000-0000-0000-0000-000000000000","attempt":0,"request":{"type":"timer","due_at":1},"executor":"infrastructure","target":{"kind":"any"},"trace_id":"00000000-0000-0000-0000-000000000000","trace_context":{},"idempotency_key":"key"}"#
        );
    }
}

#[test]
fn delayed_ingress_keys_preserve_their_timestamp_precision() {
    let id = Uuid::nil();
    let due_at = chrono::DateTime::from_timestamp(123, 456_789_000).unwrap();
    let trace_id = Uuid::nil();
    let timer = WakeCommand::timer_interrupt(due_at, id, "tick", 1, trace_id);
    let WakeCommand::TimerInterrupt { timer: payload, .. } = &timer else {
        panic!("expected timer interrupt");
    };
    let ingress = WsIngressCommand::timer_interrupt(payload.clone(), due_at, trace_id);
    assert_eq!(timer.dedupe_key(), format!("timer-interrupt:{id}:tick:123"));
    assert_eq!(ingress.dedupe_key(), timer.dedupe_key());

    let intent = WakeCommand::orchestration_intent(due_at, id, "changed", trace_id);
    let WakeCommand::OrchestrationIntent { wake: payload, .. } = &intent else {
        panic!("expected orchestration intent");
    };
    let ingress = WsIngressCommand::orchestration_intent(payload.clone(), due_at, trace_id);
    assert_eq!(
        intent.dedupe_key(),
        format!("orchestration-intent:{id}:changed:123456")
    );
    assert_eq!(ingress.dedupe_key(), intent.dedupe_key());
}
