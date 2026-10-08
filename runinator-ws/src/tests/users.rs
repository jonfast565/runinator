//! user administration and API keys: the last-enabled-admin guard, and key creation, rotation, and
//! ownership for admin and non-admin callers.

use super::*;
use std::{collections::BTreeMap, net::SocketAddr};

use axum::extract::ConnectInfo;
use chrono::{Duration as ChronoDuration, Utc};
use runinator_auth::enroll::EnrollToken;
use runinator_engine::services::ReplicaRegistry;
use runinator_models::auth::{
    AgentEnrollmentRequestBody, AgentEnrollmentToken, AgentEnrollmentTokenRecord,
    EnrollAgentRequest, LoginRequest,
};
use runinator_models::rbac::{PlatformRole, SystemRole};
use runinator_models::replicas::{
    ReplicaHeartbeatRequest, ReplicaKind, ReplicaRegistrationRequest,
};
use runinator_secrets::secret_cipher::SecretCipher;

#[tokio::test]
async fn user_admin_handlers_preserve_last_enabled_admin() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let admin = db.create_user("admin".into(), None, None).await.unwrap();
    let admin_id = admin.id.expect("admin id");
    db.upsert_role_assignment(
        PrincipalKind::User,
        admin_id,
        runinator_models::rbac::ScopeRef::PLATFORM,
        runinator_models::rbac::Role::Platform(runinator_models::rbac::PlatformRole::Admin),
        None,
    )
    .await
    .unwrap();
    let ctx = AuthContext {
        principal_id: Some(admin_id),
        session_id: None,
        platform_role: Some(runinator_models::rbac::PlatformRole::Admin),
        assignments: Vec::new(),
        system_role: None,
        action_ceiling: Vec::new(),
        kind: PrincipalKind::User,
        org_id: None,
    };

    let (status, _) = crate::handlers::auth::update_user::<SqliteDb>(
        Extension(db.clone()),
        Extension(ctx.clone()),
        Path(admin_id),
        ValidatedJson(UpdateUserRequest {
            email: None,
            password: None,
            platform_role: Some(None),
            disabled: None,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = crate::handlers::auth::update_user::<SqliteDb>(
        Extension(db.clone()),
        Extension(ctx.clone()),
        Path(admin_id),
        ValidatedJson(UpdateUserRequest {
            email: None,
            password: None,
            platform_role: None,
            disabled: Some(true),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = crate::handlers::auth::delete_user::<SqliteDb>(
        Extension(db.clone()),
        Extension(ctx),
        Path(admin_id),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let second = db.create_user("second".into(), None, None).await.unwrap();
    db.upsert_role_assignment(
        PrincipalKind::User,
        second.id.unwrap(),
        runinator_models::rbac::ScopeRef::PLATFORM,
        runinator_models::rbac::Role::Platform(runinator_models::rbac::PlatformRole::Admin),
        None,
    )
    .await
    .unwrap();
    let (status, _) = crate::handlers::auth::update_user::<SqliteDb>(
        Extension(db.clone()),
        Extension(AuthContext {
            principal_id: second.id,
            session_id: None,
            platform_role: Some(runinator_models::rbac::PlatformRole::Admin),
            assignments: Vec::new(),
            system_role: None,
            action_ceiling: Vec::new(),
            kind: PrincipalKind::User,
            org_id: None,
        }),
        Path(admin_id),
        ValidatedJson(UpdateUserRequest {
            email: None,
            password: None,
            platform_role: Some(None),
            disabled: None,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn current_user_can_update_profile_and_change_password_without_losing_current_session() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let user = db
        .create_user(
            "alice".into(),
            None,
            Some(crate::auth::hash_password("old-password").unwrap()),
        )
        .await
        .unwrap();
    let user_id = user.id.unwrap();
    let now = Utc::now();
    let current_id = Uuid::new_v4();
    let other_id = Uuid::new_v4();
    for id in [current_id, other_id] {
        db.create_session(runinator_models::auth::AuthSession {
            id,
            user_id,
            refresh_token_hash: format!("hash-{id}"),
            expires_at: now + ChronoDuration::hours(1),
            revoked: false,
            refresh_count: 0,
            created_at: now,
            last_seen_at: now,
            user_agent: Some("test-client".into()),
            ip_address: Some("127.0.0.1".into()),
        })
        .await
        .unwrap();
    }
    let ctx = AuthContext {
        principal_id: Some(user_id),
        session_id: Some(current_id),
        platform_role: Some(PlatformRole::Member),
        assignments: Vec::new(),
        system_role: None,
        action_ceiling: Vec::new(),
        kind: PrincipalKind::User,
        org_id: None,
    };

    let (status, _) = crate::handlers::auth::update_current_user::<SqliteDb>(
        Extension(db.clone()),
        Extension(ctx.clone()),
        ValidatedJson(runinator_models::auth::UpdateCurrentUserRequest {
            email: Some(Some("alice@example.com".into())),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        db.fetch_user(user_id)
            .await
            .unwrap()
            .unwrap()
            .email
            .as_deref(),
        Some("alice@example.com")
    );

    let (status, _) = crate::handlers::auth::change_current_password::<SqliteDb>(
        Extension(db.clone()),
        Extension(ctx.clone()),
        ValidatedJson(runinator_models::auth::ChangePasswordRequest {
            current_password: "wrong".into(),
            new_password: "new-password".into(),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = crate::handlers::auth::change_current_password::<SqliteDb>(
        Extension(db.clone()),
        Extension(ctx),
        ValidatedJson(runinator_models::auth::ChangePasswordRequest {
            current_password: "old-password".into(),
            new_password: "new-password".into(),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!db.fetch_session(current_id).await.unwrap().unwrap().revoked);
    assert!(db.fetch_session(other_id).await.unwrap().unwrap().revoked);
    let credential = db
        .fetch_local_credential("alice".into())
        .await
        .unwrap()
        .unwrap();
    assert!(crate::auth::verify_password(
        "new-password",
        &credential.password_hash
    ));

    drop(db);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn login_requires_an_enabled_organization_membership() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let user = db
        .create_user(
            "unassigned".into(),
            None,
            Some(crate::auth::hash_password("secret-pass").unwrap()),
        )
        .await
        .unwrap();
    let user_id = user.id.expect("user id");
    let auth_config = Arc::new(crate::auth::AuthConfig {
        enabled: true,
        jwt_secret: b"test-secret".to_vec(),
        jwt_secret_previous: None,
        access_ttl_secs: 3600,
        refresh_ttl_secs: 86_400,
    });
    let login = || LoginRequest {
        username: "unassigned".into(),
        password: "secret-pass".into(),
    };

    let (status, _) = crate::handlers::auth::login::<SqliteDb>(
        Extension(db.clone()),
        Extension(auth_config.clone()),
        ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))),
        axum::http::HeaderMap::new(),
        ValidatedJson(login()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let org_id = db
        .create_org("Acme".into(), "acme".into())
        .await
        .unwrap()
        .id
        .expect("organization id");
    db.add_org_member(org_id, user_id, OrgRole::Member)
        .await
        .unwrap();

    let (status, _) = crate::handlers::auth::login::<SqliteDb>(
        Extension(db.clone()),
        Extension(auth_config),
        ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1))),
        axum::http::HeaderMap::new(),
        ValidatedJson(login()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    drop(db);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn bootstrap_admin_logs_in_and_refreshes_without_an_organization() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    seed_bootstrap_admin(db.as_ref(), "implicit-admin:secret-pass", false)
        .await
        .unwrap();
    let config = Arc::new(crate::auth::AuthConfig {
        enabled: true,
        jwt_secret: b"test-secret".to_vec(),
        jwt_secret_previous: None,
        access_ttl_secs: 3600,
        refresh_ttl_secs: 86400,
    });
    let (status, Json(body)) = crate::handlers::auth::login::<SqliteDb>(
        Extension(db.clone()),
        Extension(config.clone()),
        ConnectInfo(SocketAddr::from(([127, 11, 0, 1], 0))),
        axum::http::HeaderMap::new(),
        ValidatedJson(LoginRequest {
            username: "implicit-admin".into(),
            password: "secret-pass".into(),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body = serde_json::to_value(body).unwrap();
    let token = body["refresh_token"].as_str().unwrap().to_string();
    let (status, _) = crate::handlers::auth::refresh::<SqliteDb>(
        Extension(db.clone()),
        Extension(config),
        ConnectInfo(SocketAddr::from(([127, 11, 0, 1], 0))),
        axum::http::HeaderMap::new(),
        ValidatedJson(runinator_models::auth::RefreshRequest {
            refresh_token: token,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(db.list_orgs().await.unwrap().is_empty());
    drop(db);
    let _ = std::fs::remove_file(path);
}

#[test]
fn user_platform_patch_distinguishes_absent_null_and_admin() {
    use runinator_platform::validation::Validate;
    for (json, expected) in [
        (serde_json::json!({}), None),
        (serde_json::json!({"platform_role":null}), Some(None)),
        (
            serde_json::json!({"platform_role":"admin"}),
            Some(Some(PlatformRole::Admin)),
        ),
    ] {
        let request: UpdateUserRequest = serde_json::from_value(json).unwrap();
        assert_eq!(request.platform_role, expected);
        assert!(request.validate().is_ok());
    }
    let request: UpdateUserRequest =
        serde_json::from_value(serde_json::json!({"platform_role":"member"})).unwrap();
    assert!(request.validate().is_err());
}

#[tokio::test]
async fn api_key_handlers_support_admin_user_keys_and_rotation() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let admin = db.create_user("admin".into(), None, None).await.unwrap();
    let user = db.create_user("operator".into(), None, None).await.unwrap();
    let admin_ctx = AuthContext {
        principal_id: admin.id,
        session_id: None,
        platform_role: Some(runinator_models::rbac::PlatformRole::Admin),
        assignments: Vec::new(),
        system_role: None,
        action_ceiling: Vec::new(),
        kind: PrincipalKind::User,
        org_id: None,
    };
    let user_id = user.id.expect("user id");

    let (status, _) = crate::handlers::auth::create_api_key::<SqliteDb>(
        Extension(db.clone()),
        Extension(admin_ctx.clone()),
        ValidatedJson(CreateApiKeyRequest {
            name: "operator key".into(),
            principal_kind: PrincipalKind::User,
            principal_id: user_id,
            system_role: None,
            org_id: None,
            action_ceiling: Vec::new(),
            expires_at: None,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let keys = db.list_api_keys(Some(user_id)).await.unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].name, "operator key");
    assert_eq!(keys[0].principal_kind, PrincipalKind::User);

    let key_id = keys[0].id.expect("key id");
    let (status, _) = crate::handlers::auth::update_api_key::<SqliteDb>(
        Extension(db.clone()),
        Extension(admin_ctx.clone()),
        Path(key_id),
        ValidatedJson(UpdateApiKeyRequest {
            name: Some("renamed key".into()),
            expires_at: Some(None),
            disabled: Some(false),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated = db.fetch_api_key(key_id).await.unwrap().unwrap();
    assert_eq!(updated.key.name, "renamed key");

    let (status, _) = crate::handlers::auth::rotate_api_key::<SqliteDb>(
        Extension(db.clone()),
        Extension(admin_ctx),
        Path(key_id),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let old = db.fetch_api_key(key_id).await.unwrap().unwrap();
    assert!(old.key.disabled);
    let keys = db.list_api_keys(Some(user_id)).await.unwrap();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys.iter().filter(|key| !key.disabled).count(), 1);
    assert!(keys.iter().any(|key| key.name == "renamed key"));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn non_admin_api_key_creation_stays_owned_by_caller() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let caller = db.create_user("caller".into(), None, None).await.unwrap();
    let other = db.create_user("other".into(), None, None).await.unwrap();
    let caller_id = caller.id.expect("caller id");
    let other_id = other.id.expect("other id");

    let (status, _) = crate::handlers::auth::create_api_key::<SqliteDb>(
        Extension(db.clone()),
        Extension(AuthContext {
            principal_id: Some(caller_id),
            session_id: None,
            platform_role: None,
            assignments: Vec::new(),
            system_role: None,
            action_ceiling: Vec::new(),
            kind: PrincipalKind::User,
            org_id: None,
        }),
        ValidatedJson(CreateApiKeyRequest {
            name: "attempted service key".into(),
            principal_kind: PrincipalKind::Service,
            principal_id: other_id,
            system_role: Some(runinator_models::rbac::SystemRole::Worker),
            org_id: None,
            action_ceiling: Vec::new(),
            expires_at: None,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let caller_keys = db.list_api_keys(Some(caller_id)).await.unwrap();
    assert!(caller_keys.is_empty());
    assert!(db.list_api_keys(Some(other_id)).await.unwrap().is_empty());

    let _ = std::fs::remove_file(path);
}

async fn store_enrollment_token(
    db: &SqliteDb,
    labels: BTreeMap<String, String>,
    expires_at: chrono::DateTime<Utc>,
    permanent: bool,
) -> EnrollToken {
    let token = EnrollToken::generate("https://runinator.example", None);
    let now = Utc::now();
    db.create_agent_enrollment_token(AgentEnrollmentTokenRecord {
        token: AgentEnrollmentToken {
            token_id: token.token_id.clone(),
            org_id: Some(Uuid::new_v4()),
            labels,
            service_url: token.service_url.clone(),
            cluster_id: token.cluster_id,
            spki_pin: None,
            permanent,
            expires_at,
            consumed_at: None,
            issued_by: None,
            created_at: now,
        },
        sealed_secret: SecretCipher::from_env().encrypt(&token.secret),
    })
    .await
    .unwrap();
    token
}

#[tokio::test]
async fn a_non_admin_enrollment_operator_can_create_permanent_access() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let (status, _) = crate::handlers::auth::create_agent_enrollment_token::<SqliteDb>(
        Extension(db.clone()),
        Extension(AuthContext {
            principal_id: Some(Uuid::new_v4()),
            session_id: None,
            platform_role: Some(PlatformRole::Operator),
            assignments: Vec::new(),
            system_role: None,
            action_ceiling: Vec::new(),
            kind: PrincipalKind::User,
            org_id: None,
        }),
        ValidatedJson(runinator_models::auth::CreateAgentEnrollmentTokenRequest {
            ttl_seconds: 900,
            org_id: None,
            labels: BTreeMap::new(),
            service_url: "https://runinator.example".to_string(),
            cluster_id: None,
            spki_pin: None,
            permanent: true,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tokens = db.list_agent_enrollment_tokens().await.unwrap();
    assert_eq!(tokens.len(), 1);
    assert!(tokens[0].permanent);

    let _ = std::fs::remove_file(path);
}

fn enrollment_request(token: &EnrollToken, labels: BTreeMap<String, String>) -> EnrollAgentRequest {
    let request_body = AgentEnrollmentRequestBody {
        instance_id: format!("agent-{}", token.token_id),
        display_name: Some("test agent".to_string()),
        labels,
    };
    let canonical = serde_json::to_vec(&request_body).unwrap();
    EnrollAgentRequest {
        token_id: token.token_id.clone(),
        request_body,
        proof: runinator_platform::encoding::base64_url_encode(token.proof(&canonical)),
    }
}

async fn redeem(
    db: Arc<SqliteDb>,
    request: EnrollAgentRequest,
    ip: [u8; 4],
) -> (StatusCode, serde_json::Value) {
    let (status, Json(body)) = crate::handlers::auth::enroll_agent::<SqliteDb>(
        Extension(db),
        ConnectInfo(SocketAddr::from((ip, 49152))),
        ValidatedJson(request),
    )
    .await;
    (status, serde_json::to_value(body).unwrap())
}

#[tokio::test]
async fn agent_enrollment_is_single_use_and_mints_a_scoped_non_admin_key() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let labels = BTreeMap::from([
        ("site".to_string(), "home".to_string()),
        ("gpu".to_string(), "true".to_string()),
    ]);
    let token = store_enrollment_token(
        db.as_ref(),
        labels.clone(),
        Utc::now() + ChronoDuration::minutes(5),
        false,
    )
    .await;
    let request = enrollment_request(
        &token,
        BTreeMap::from([("site".to_string(), "home".to_string())]),
    );

    let (status, _) = redeem(db.clone(), request.clone(), [127, 10, 0, 1]).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = redeem(db.clone(), request, [127, 10, 0, 2]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let keys = db.list_api_keys(None).await.unwrap();
    assert_eq!(keys.len(), 1);
    let record = db
        .fetch_api_key(keys[0].id.expect("agent key id"))
        .await
        .unwrap()
        .expect("agent key record");
    assert_eq!(record.key.principal_kind, PrincipalKind::Service);
    assert_eq!(
        record.key.system_role,
        Some(runinator_models::rbac::SystemRole::Agent)
    );
    assert!(record.key.org_id.is_some());
    assert!(record.key.expires_at.is_some());

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn worker_settings_are_readable_by_agents_and_report_when_configured() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let agent = AuthContext {
        principal_id: Some(Uuid::now_v7()),
        session_id: None,
        platform_role: None,
        assignments: Vec::new(),
        system_role: Some(SystemRole::Agent),
        action_ceiling: Vec::new(),
        kind: PrincipalKind::Service,
        org_id: None,
    };

    let (status, Json(body)) = crate::handlers::auth::worker_settings::<SqliteDb>(
        Extension(db.clone()),
        Extension(agent.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body = serde_json::to_value(body).unwrap();
    assert_eq!(body["configured"], false);
    assert_eq!(body["values"]["max_concurrent_actions"], 4);

    let (status, _) = crate::handlers::auth::worker_settings::<SqliteDb>(
        Extension(db.clone()),
        Extension(user_ctx(Uuid::now_v7())),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let mut settings = runinator_models::server_settings::ServerSettings::default();
    settings.workers.max_concurrent_actions = 12;
    runinator_engine::settings::save_server_settings(db.as_ref(), &settings)
        .await
        .unwrap();
    let (status, Json(body)) =
        crate::handlers::auth::worker_settings::<SqliteDb>(Extension(db.clone()), Extension(agent))
            .await;
    assert_eq!(status, StatusCode::OK);
    let body = serde_json::to_value(body).unwrap();
    assert_eq!(body["configured"], true);
    assert_eq!(body["values"]["max_concurrent_actions"], 12);

    drop(db);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn permanent_agent_enrollment_mints_a_non_expiring_key() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let token = store_enrollment_token(
        db.as_ref(),
        BTreeMap::new(),
        Utc::now() + ChronoDuration::minutes(5),
        true,
    )
    .await;

    let (status, body) = redeem(
        db.clone(),
        enrollment_request(&token, BTreeMap::new()),
        [127, 10, 0, 8],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.get("expires_at"), Some(&serde_json::Value::Null));
    let keys = db.list_api_keys(None).await.unwrap();
    assert_eq!(keys.len(), 1);
    assert!(keys[0].expires_at.is_none());

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn invalidating_an_enrolled_machine_revokes_its_key_and_kicks_its_replicas() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let token = store_enrollment_token(
        db.as_ref(),
        BTreeMap::new(),
        Utc::now() + ChronoDuration::minutes(5),
        true,
    )
    .await;
    let (status, _) = redeem(
        db.clone(),
        enrollment_request(&token, BTreeMap::new()),
        [127, 10, 0, 9],
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let key = db.list_api_keys(None).await.unwrap().remove(0);
    let machine_id = key.principal_id;
    let agent_ctx = AuthContext {
        principal_id: Some(machine_id),
        session_id: None,
        platform_role: None,
        assignments: Vec::new(),
        system_role: Some(runinator_models::rbac::SystemRole::Agent),
        action_ceiling: Vec::new(),
        kind: PrincipalKind::Service,
        org_id: key.org_id,
    };
    let replica = ReplicaRegistry::new(db.clone())
        .register(
            ReplicaRegistrationRequest {
                replica_id: None,
                replica_type: ReplicaKind::Worker,
                instance_id: "invalidated-machine".to_string(),
                runtime_id: "runtime-a".to_string(),
                display_name: Some("invalidated machine".to_string()),
                host: None,
                port: None,
                base_path: None,
                version: None,
                attributes: json!({}),
            },
            None,
            &agent_ctx,
        )
        .await
        .unwrap();
    let admin_ctx = AuthContext {
        principal_id: Some(Uuid::new_v4()),
        session_id: None,
        platform_role: Some(PlatformRole::Admin),
        assignments: Vec::new(),
        system_role: None,
        action_ceiling: Vec::new(),
        kind: PrincipalKind::User,
        org_id: None,
    };
    let registry = Arc::new(ReplicaRegistry::new(db.clone()));
    let (status, body) = crate::handlers::agents::list_machines::<SqliteDb>(
        Extension(registry.clone()),
        Extension(admin_ctx.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let crate::models::ApiResponse::JsonList(machines) = body.0 else {
        panic!("machine list returned the wrong response shape");
    };
    assert_eq!(machines.len(), 1);
    assert_eq!(
        machines[0]
            .get("machine_id")
            .and_then(|value| value.as_str())
            .map(str::to_owned),
        Some(machine_id.to_string())
    );
    assert_eq!(
        machines[0]
            .get("permanent")
            .and_then(|value| value.as_bool()),
        Some(true)
    );

    let (events, _receiver) = tokio::sync::broadcast::channel(8);
    let event_bus = crate::events::EventBus::new(events, Arc::new(InMemoryBroker::new()));
    let (status, _) = crate::handlers::agents::invalidate_machine::<SqliteDb>(
        Extension(registry),
        Extension(event_bus),
        Extension(admin_ctx),
        Path(machine_id),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        db.fetch_service_account(machine_id)
            .await
            .unwrap()
            .expect("enrolled machine")
            .disabled
    );
    assert!(db.list_api_keys(Some(machine_id)).await.unwrap()[0].disabled);
    let kicked = db
        .fetch_replica(replica.replica_id)
        .await
        .unwrap()
        .expect("registered replica");
    assert_eq!(
        kicked.status,
        runinator_models::replicas::ReplicaStatus::Offline
    );
    assert!(kicked.kicked_at.is_some());
    assert!(
        !ReplicaRegistry::new(db.clone())
            .agent_owns_replica(&agent_ctx, replica.replica_id)
            .await
            .unwrap()
    );

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn agent_enrollment_rejections_are_uniform_and_labels_cannot_be_widened() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let allowed = BTreeMap::from([("site".to_string(), "home".to_string())]);

    let wrong_proof_token = store_enrollment_token(
        db.as_ref(),
        allowed.clone(),
        Utc::now() + ChronoDuration::minutes(5),
        false,
    )
    .await;
    let mut wrong_proof = enrollment_request(&wrong_proof_token, allowed.clone());
    wrong_proof.proof = runinator_platform::encoding::base64_url_encode([0_u8; 32]);

    let expired_token = store_enrollment_token(
        db.as_ref(),
        allowed.clone(),
        Utc::now() - ChronoDuration::minutes(1),
        false,
    )
    .await;
    let expired = enrollment_request(&expired_token, allowed.clone());

    let widened_token = store_enrollment_token(
        db.as_ref(),
        allowed,
        Utc::now() + ChronoDuration::minutes(5),
        false,
    )
    .await;
    let widened = enrollment_request(
        &widened_token,
        BTreeMap::from([
            ("site".to_string(), "home".to_string()),
            ("gpu".to_string(), "true".to_string()),
        ]),
    );

    let missing = EnrollAgentRequest {
        token_id: "missing-token".to_string(),
        request_body: AgentEnrollmentRequestBody {
            instance_id: "missing".to_string(),
            display_name: None,
            labels: BTreeMap::new(),
        },
        proof: runinator_platform::encoding::base64_url_encode([0_u8; 32]),
    };

    let failures = [
        redeem(db.clone(), wrong_proof, [127, 11, 0, 1]).await,
        redeem(db.clone(), expired, [127, 11, 0, 2]).await,
        redeem(db.clone(), widened, [127, 11, 0, 3]).await,
        redeem(db.clone(), missing, [127, 11, 0, 4]).await,
    ];
    for (status, body) in &failures {
        assert_eq!(*status, StatusCode::UNAUTHORIZED);
        assert_eq!(body, &failures[0].1);
    }
    assert!(db.list_api_keys(None).await.unwrap().is_empty());

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn agent_principals_cannot_mutate_another_agents_replica_through_the_registry_service() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let registry = Arc::new(ReplicaRegistry::new(db.clone()));
    let owner_id = Uuid::new_v4();
    let owner = AuthContext {
        principal_id: Some(owner_id),
        session_id: None,
        platform_role: None,
        assignments: Vec::new(),
        system_role: Some(runinator_models::rbac::SystemRole::Agent),
        action_ceiling: Vec::new(),
        kind: PrincipalKind::Service,
        org_id: None,
    };
    let request = ReplicaRegistrationRequest {
        replica_id: None,
        replica_type: ReplicaKind::Worker,
        instance_id: "owned-agent".to_string(),
        runtime_id: "runtime-a".to_string(),
        display_name: None,
        host: None,
        port: None,
        base_path: None,
        version: None,
        attributes: json!({}),
    };
    let (status, _) = crate::handlers::replicas::register_replica::<SqliteDb>(
        Extension(registry.clone()),
        Extension(owner),
        axum::http::HeaderMap::new(),
        ConnectInfo(SocketAddr::from(([127, 12, 0, 1], 49152))),
        ValidatedJson(request),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let replica = db
        .fetch_replicas(None, None, Utc::now() - ChronoDuration::minutes(1))
        .await
        .unwrap()
        .remove(0);
    assert_eq!(replica.registered_by_principal_id, Some(owner_id));

    let intruder = AuthContext {
        principal_id: Some(Uuid::new_v4()),
        session_id: None,
        platform_role: None,
        assignments: Vec::new(),
        system_role: Some(runinator_models::rbac::SystemRole::Agent),
        action_ceiling: Vec::new(),
        kind: PrincipalKind::Service,
        org_id: None,
    };
    let (status, _) = crate::handlers::replicas::heartbeat_replica::<SqliteDb>(
        Extension(registry),
        Extension(intruder),
        axum::http::HeaderMap::new(),
        ConnectInfo(SocketAddr::from(([127, 12, 0, 2], 49152))),
        Path(replica.replica_id),
        ValidatedJson(ReplicaHeartbeatRequest {
            runtime_id: "runtime-a".to_string(),
            display_name: Some("hijacked".to_string()),
            host: None,
            port: None,
            base_path: None,
            attributes: json!({}),
        }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_ne!(
        db.fetch_replica(replica.replica_id)
            .await
            .unwrap()
            .unwrap()
            .display_name
            .as_deref(),
        Some("hijacked")
    );

    let _ = std::fs::remove_file(path);
}
