//! broker relay authorization and lifecycle behavior.

use super::*;
use runinator_comm::ReplicaAvailability;
use runinator_database::sqlite::SqliteDb;
use runinator_models::{
    auth::PrincipalKind,
    rbac::SystemRole,
    replicas::{ReplicaRegistrationRequest, ReplicaStatus},
};

fn relay_context(role: SystemRole, principal_id: Uuid) -> AuthContext {
    AuthContext {
        principal_id: Some(principal_id),
        session_id: None,
        kind: PrincipalKind::Service,
        platform_role: None,
        assignments: Vec::new(),
        system_role: Some(role),
        action_ceiling: Vec::new(),
        org_id: None,
    }
}

fn availability(kind: ReplicaKind, replica_id: Uuid, instance_id: &str) -> ReplicaAvailability {
    ReplicaAvailability::Available {
        registration: ReplicaRegistrationRequest {
            replica_id: Some(replica_id),
            replica_type: kind,
            instance_id: instance_id.to_string(),
            runtime_id: replica_id.to_string(),
            display_name: Some(instance_id.to_string()),
            host: None,
            port: None,
            base_path: None,
            version: None,
            attributes: runinator_models::json!({}),
        },
        providers: Vec::new(),
    }
}

async fn test_db() -> (Arc<SqliteDb>, std::path::PathBuf) {
    let path =
        std::env::temp_dir().join(format!("runinator-websocket-replica-{}.db", Uuid::new_v4()));
    let db = SqliteDb::new(path.to_str().expect("temporary path is UTF-8"))
        .await
        .expect("open sqlite database");
    db.run_init_scripts(&Vec::new())
        .await
        .expect("initialize sqlite database");
    (Arc::new(db), path)
}

#[tokio::test]
async fn desktop_availability_is_registered_by_the_websocket_principal() {
    let (db, path) = test_db().await;
    let registry = ReplicaRegistry::new(db);
    let owner = Uuid::now_v7();
    let replica_id = Uuid::now_v7();
    let context = relay_context(SystemRole::Agent, owner);
    let availability = availability(ReplicaKind::Worker, replica_id, "desktop-test");

    authorize_relay_availability(&registry, &context, &availability, ReplicaKind::Worker)
        .await
        .expect("desktop worker availability is accepted");

    let replica = registry
        .fetch(replica_id)
        .await
        .expect("fetch replica")
        .expect("desktop replica was registered");
    assert_eq!(replica.registered_by_principal_id, Some(owner));
    assert_eq!(replica.status, ReplicaStatus::Live);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn waker_relay_accepts_only_waker_lifecycle_and_wake_operations() {
    let (db, path) = test_db().await;
    let broker = runinator_broker_core::in_memory::InMemoryBroker::new();
    let context = relay_context(SystemRole::Waker, Uuid::now_v7());
    let replica_id = Uuid::now_v7();
    let command = runinator_comm::WsIngressCommand::replica_available(
        match availability(ReplicaKind::Waker, replica_id, "outside-waker") {
            ReplicaAvailability::Available { registration, .. } => registration,
            ReplicaAvailability::Offline { .. } => unreachable!(),
        },
        Vec::new(),
    );

    let accepted = handle_broker_relay_request(
        db.clone(),
        &broker,
        &context,
        RelayRole::Waker,
        TcpRequest::PublishIngress {
            message: runinator_broker_core::IngressMessage {
                dedupe_key: Some(command.dedupe_key()),
                command,
                enqueued_at: chrono::Utc::now(),
            },
        },
    )
    .await;
    assert!(matches!(accepted, TcpResponse::Ok));

    let refused = handle_broker_relay_request(
        db,
        &broker,
        &context,
        RelayRole::Waker,
        TcpRequest::ReceiveIngress {
            consumer: "not-a-waker-operation".to_string(),
        },
    )
    .await;
    assert!(matches!(refused, TcpResponse::Error { .. }));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn archiver_relay_cannot_register_as_a_different_replica_kind() {
    let (db, path) = test_db().await;
    let broker = runinator_broker_core::in_memory::InMemoryBroker::new();
    let context = relay_context(SystemRole::Replica, Uuid::now_v7());
    let command = runinator_comm::WsIngressCommand::replica_available(
        match availability(ReplicaKind::Waker, Uuid::now_v7(), "wrong-kind") {
            ReplicaAvailability::Available { registration, .. } => registration,
            ReplicaAvailability::Offline { .. } => unreachable!(),
        },
        Vec::new(),
    );

    let response = handle_broker_relay_request(
        db,
        &broker,
        &context,
        RelayRole::Archiver,
        TcpRequest::PublishIngress {
            message: runinator_broker_core::IngressMessage {
                dedupe_key: Some(command.dedupe_key()),
                command,
                enqueued_at: chrono::Utc::now(),
            },
        },
    )
    .await;
    assert!(matches!(response, TcpResponse::Error { .. }));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn lifecycle_relay_refusals_preserve_errors_and_registration_ownership() {
    let (db, path) = test_db().await;
    let registry = ReplicaRegistry::new(db.clone());
    let broker = runinator_broker_core::in_memory::InMemoryBroker::new();
    let owner = relay_context(SystemRole::Waker, Uuid::now_v7());
    let stranger = relay_context(SystemRole::Waker, Uuid::now_v7());
    let replica_id = Uuid::now_v7();
    let available = availability(ReplicaKind::Waker, replica_id, "owned-waker");
    authorize_relay_availability(&registry, &owner, &available, ReplicaKind::Waker)
        .await
        .unwrap();

    for availability in [
        available,
        ReplicaAvailability::Offline {
            replica_id,
            runtime_id: replica_id.to_string(),
        },
    ] {
        let response = handle_waker_relay_request(
            db.clone(),
            &broker,
            &stranger,
            TcpRequest::PublishIngress {
                message: runinator_broker_core::IngressMessage {
                    dedupe_key: None,
                    command: runinator_comm::WsIngressCommand::ReplicaAvailability { availability },
                    enqueued_at: chrono::Utc::now(),
                },
            },
        )
        .await;
        let TcpResponse::Error { message } = response else {
            panic!("another principal's lifecycle must be refused");
        };
        assert_eq!(
            message,
            crate::errors::RELAY_REPLICA_NOT_OWNED
                .error(replica_id)
                .to_string()
        );
        let replica = registry.fetch(replica_id).await.unwrap().unwrap();
        assert_eq!(replica.registered_by_principal_id, owner.principal_id);
        assert_eq!(replica.status, ReplicaStatus::Live);
    }

    for role in [RelayRole::Worker, RelayRole::Waker, RelayRole::Archiver] {
        let request = TcpRequest::ReceiveIngress {
            consumer: "refused".into(),
        };
        let expected = crate::errors::RELAY_OPERATION_REFUSED
            .error(request.operation_name())
            .to_string();
        let response =
            handle_broker_relay_request(db.clone(), &broker, &owner, role, request).await;
        let TcpResponse::Error { message } = response else {
            panic!("ingress consumption must be refused");
        };
        assert_eq!(message, expected);
    }
    let _ = std::fs::remove_file(path);
}
