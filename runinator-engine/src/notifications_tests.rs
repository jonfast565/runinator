use super::*;
use runinator_models::notifications::{
    NewNotificationPolicy, NotificationChannel, NotificationEvent, NotificationSeverity,
};
use runinator_models::settings::{SettingKind, SettingRecord};
use runinator_secrets::{secret_cipher::SecretCipher, stored_secret::StoredSecret};
use runinator_store::{
    DatabaseImpl,
    roles::{NotificationStore, SettingStore},
};

use runinator_broker_core::UiEventPublisher;

fn policy(channel: NotificationChannel, target: Option<&str>) -> NotificationPolicy {
    let provider = (channel == NotificationChannel::Provider).then(|| "teams".into());
    let function = (channel == NotificationChannel::Provider).then(|| "send_message".into());
    NotificationPolicy {
        id: Uuid::nil(),
        org_id: None,
        workflow_id: None,
        name: "oncall".into(),
        event: NotificationEvent::RunFailed,
        severity: NotificationSeverity::Critical,
        channel,
        target: target.map(|t| t.to_string()),
        provider,
        function,
        interactive: false,
        threshold_seconds: None,
        enabled: true,
        managed_by: None,
        configuration: Value::Null,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }
}

fn context() -> EmissionContext {
    EmissionContext {
        workflow_run_id: Some(Uuid::nil()),
        node_id: Some("build".into()),
        title: "nightly failed".into(),
        body: "it broke".into(),
        metadata: Value::Null,
        occurrence: "run_failed:x".into(),
    }
}

#[test]
fn provider_delivery_renders_standard_envelope() {
    let configuration = delivery_configuration(
        &policy(NotificationChannel::Provider, Some("operations")),
        "operations",
        &context(),
        None,
    );
    assert_eq!(
        configuration.get("target").and_then(|v| v.as_str()),
        Some("operations")
    );
    assert_eq!(
        configuration.get("title").and_then(|v| v.as_str()),
        Some("nightly failed")
    );
    assert_eq!(
        configuration.get("body").and_then(|v| v.as_str()),
        Some("it broke")
    );
}

#[test]
fn policy_configuration_overrides_generated_fields() {
    let mut custom = policy(NotificationChannel::Provider, Some("operations"));
    custom.configuration = runinator_models::json!({ "body": "custom" });
    let configuration = delivery_configuration(&custom, "operations", &context(), None);
    assert_eq!(
        configuration.get("body").and_then(|v| v.as_str()),
        Some("custom")
    );
    assert_eq!(
        configuration.get("target").and_then(|v| v.as_str()),
        Some("operations")
    );
}

#[test]
fn explicit_provider_receives_the_standard_notification_envelope() {
    let custom = policy(NotificationChannel::Provider, Some("operations"));
    let configuration = delivery_configuration(&custom, "operations", &context(), None);
    assert_eq!(
        configuration.get("target").and_then(|value| value.as_str()),
        Some("operations")
    );
    assert_eq!(
        configuration.get("title").and_then(|value| value.as_str()),
        Some("nightly failed")
    );
    assert_eq!(
        configuration
            .get("severity")
            .and_then(|value| value.as_str()),
        Some("critical")
    );
}

#[test]
fn a_global_policy_covers_every_workflow() {
    let global = policy(NotificationChannel::App, None);
    assert!(policy_covers(&global, Uuid::now_v7()));
}

#[test]
fn a_scoped_policy_covers_only_its_workflow() {
    let workflow_id = Uuid::now_v7();
    let mut scoped = policy(NotificationChannel::App, None);
    scoped.workflow_id = Some(workflow_id);
    assert!(policy_covers(&scoped, workflow_id));
    assert!(!policy_covers(&scoped, Uuid::now_v7()));
}

#[test]
fn parked_covers_the_blocked_states_only() {
    assert!(is_parked(WorkflowStatus::Waiting));
    assert!(is_parked(WorkflowStatus::Parked));
    assert!(is_parked(WorkflowStatus::Sleeping));
    assert!(is_parked(WorkflowStatus::ApprovalRequired));
    assert!(is_parked(WorkflowStatus::InputRequired));
    assert!(is_parked(WorkflowStatus::Blocked));
    // a run doing work is late, not parked; `run_sla_breached` is the event for that.
    assert!(!is_parked(WorkflowStatus::Running));
    assert!(!is_parked(WorkflowStatus::Queued));
}

#[test]
fn durations_render_at_the_right_granularity() {
    assert_eq!(humanize_seconds(45), "45s");
    assert_eq!(humanize_seconds(90), "1m");
    assert_eq!(humanize_seconds(3660), "1h1m");
    assert_eq!(humanize_seconds(90000), "1d1h");
    // a clock skew that makes an age negative must not render as a nonsense duration.
    assert_eq!(humanize_seconds(-5), "0s");
}

#[test]
fn secret_expiry_context_contains_metadata_but_not_the_secret() {
    let expires_at = chrono::Utc::now() + chrono::Duration::hours(2);
    let record = SettingRecord {
        org_id: None,
        id: uuid::Uuid::now_v7(),
        kind: SettingKind::Secret,
        scope: "github".into(),
        name: "token".into(),
        value: b"ciphertext".to_vec(),
        updated_at: 1,
    };
    let context = secret_expiry_context(&record, expires_at, 86_400, 7_200);

    assert!(context.title.contains("github/token"));
    assert_eq!(
        context.metadata.get("scope").and_then(Value::as_str),
        Some("github")
    );
    assert!(!context.body.contains("ciphertext"));
    assert!(context.occurrence.starts_with("secret_expiring:"));
    assert_eq!(context.occurrence.len(), "secret_expiring:".len() + 64);
}

#[test]
fn expiry_is_read_only_from_secret_envelopes() {
    let cipher = SecretCipher::new("test-key");
    let expires_at = chrono::Utc::now() + chrono::Duration::days(1);
    let encoded = StoredSecret::new("token".into(), Some(expires_at))
        .encode()
        .unwrap();
    let secret = SettingRecord {
        org_id: None,
        id: uuid::Uuid::now_v7(),
        kind: SettingKind::Secret,
        scope: "github".into(),
        name: "token".into(),
        value: cipher.encrypt(&encoded),
        updated_at: 1,
    };
    let mut config = secret.clone();
    config.kind = SettingKind::Config;

    assert_eq!(secret_expiry(&cipher, &secret), Some(expires_at));
    assert_eq!(secret_expiry(&cipher, &config), None);
}

#[tokio::test]
async fn repeated_secret_expiry_scans_emit_one_notification() {
    use runinator_broker_core::in_memory::InMemoryBroker;
    use runinator_database::sqlite::SqliteDb;

    let path = std::env::temp_dir().join(format!("runinator-secret-expiry-{}.db", Uuid::now_v7()));
    let db = SqliteDb::new(path.to_str().unwrap()).await.unwrap();
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let policy = NewNotificationPolicy {
        org_id: None,
        workflow_id: None,
        name: "expiring secrets".into(),
        event: NotificationEvent::SecretExpiring,
        severity: NotificationSeverity::Warning,
        channel: NotificationChannel::App,
        target: None,
        provider: None,
        function: None,
        interactive: false,
        threshold_seconds: Some(3_600),
        enabled: true,
        managed_by: None,
        configuration: Value::Null,
    };
    db.create_notification_policy(&policy).await.unwrap();

    let now = chrono::Utc::now();
    let cipher = SecretCipher::from_env();
    let encoded = StoredSecret::new(
        "do-not-notify-this".into(),
        Some(now + chrono::Duration::minutes(30)),
    )
    .encode()
    .unwrap();
    db.upsert_setting(
        None,
        SettingKind::Secret,
        "github".into(),
        "token".into(),
        cipher.encrypt(&encoded),
        now.timestamp(),
    )
    .await
    .unwrap();
    let events = UiEventPublisher::new(Arc::new(InMemoryBroker::new()));

    let settings = runinator_models::server_settings::ServerSettings::default();
    scan_secret_expiry(&db, &events, now, &settings, &cipher)
        .await
        .unwrap();
    scan_secret_expiry(&db, &events, now, &settings, &cipher)
        .await
        .unwrap();

    let notifications = db
        .fetch_notifications(None, Uuid::now_v7(), false, 10)
        .await
        .unwrap();
    assert_eq!(notifications.len(), 1);
    assert!(
        !notifications[0]
            .body
            .as_deref()
            .unwrap_or_default()
            .contains("do-not-notify-this")
    );

    let _ = std::fs::remove_file(path);
}
