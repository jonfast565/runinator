use super::*;
use runinator_models::notifications::NotificationSeverity;

fn base() -> NewNotificationPolicy {
    NewNotificationPolicy {
        org_id: None,
        workflow_id: None,
        name: "oncall".into(),
        event: NotificationEvent::RunFailed,
        severity: NotificationSeverity::Critical,
        channel: NotificationChannel::Provider,
        target: Some("#oncall".into()),
        provider: Some("slack".into()),
        function: Some("send_message".into()),
        interactive: false,
        threshold_seconds: None,
        enabled: true,
        managed_by: None,
        configuration: Value::Null,
    }
}

#[test]
fn a_well_formed_policy_validates() {
    assert!(validate_policy(&base()).is_ok());
}

#[test]
fn an_external_channel_requires_a_target() {
    let mut policy = base();
    policy.target = None;
    assert!(validate_policy(&policy).is_err());
    // whitespace is not a target either.
    policy.target = Some("   ".into());
    assert!(validate_policy(&policy).is_err());
}

#[test]
fn an_in_app_policy_needs_no_target() {
    let mut policy = base();
    policy.channel = NotificationChannel::App;
    policy.provider = None;
    policy.function = None;
    policy.target = None;
    assert!(validate_policy(&policy).is_ok());
}

#[test]
fn a_duration_event_requires_a_positive_threshold() {
    let mut policy = base();
    policy.event = NotificationEvent::RunSlaBreached;
    // inert without a threshold: the scanner would never match it.
    assert!(validate_policy(&policy).is_err());
    policy.threshold_seconds = Some(0);
    assert!(validate_policy(&policy).is_err());
    policy.threshold_seconds = Some(1800);
    assert!(validate_policy(&policy).is_ok());
}

#[test]
fn a_transition_event_needs_no_threshold() {
    let mut policy = base();
    policy.event = NotificationEvent::NodeRetryExhausted;
    assert!(validate_policy(&policy).is_ok());
}

#[test]
fn secret_expiry_policy_defaults_its_window_and_must_be_global() {
    let mut policy = base();
    policy.event = NotificationEvent::SecretExpiring;
    policy.threshold_seconds = None;
    assert!(validate_policy(&policy).is_ok());

    policy.workflow_id = Some(Uuid::now_v7());
    assert!(validate_policy(&policy).is_err());
    policy.workflow_id = None;
    policy.threshold_seconds = Some(0);
    assert!(validate_policy(&policy).is_err());
}

#[test]
fn a_policy_requires_a_name() {
    let mut policy = base();
    policy.name = "  ".into();
    assert!(validate_policy(&policy).is_err());
}
