use super::*;
#[path = "credential_export_tests/credential_runner.rs"]
mod credential_runner;
use credential_runner::CredentialRunner;

#[test]
fn credential_export_uses_the_shared_process_contract_and_profile() {
    let profile = serde_json::from_value(serde_json::json!({
        "profile_id": "00000000-0000-0000-0000-000000000001", "revision": 1, "root": "/profile", "home": "/profile/home"
    })).unwrap();
    let cancellation = CancellationToken::new();
    let export = CredentialExport {
        profile: &profile,
        timeout: Duration::from_secs(2),
        cancellation: &cancellation,
    };
    let credentials = export.run(&CredentialRunner { failure: None }).unwrap();
    assert_eq!(credentials.access_key_id(), "fixture-key");
    assert_eq!(credentials.session_token(), Some("fixture-session"));
    assert!(
        export
            .run(&CredentialRunner {
                failure: Some("timeout")
            })
            .unwrap_err()
            .to_string()
            .contains("AWS007")
    );
    assert!(
        export
            .run(&CredentialRunner {
                failure: Some("canceled")
            })
            .unwrap_err()
            .to_string()
            .contains("AWS006")
    );
}

#[test]
fn an_expired_deadline_does_not_start_the_credential_process() {
    let profile = serde_json::from_value(serde_json::json!({
        "profile_id": "00000000-0000-0000-0000-000000000001", "revision": 1, "root": "/profile"
    }))
    .unwrap();
    let cancellation = CancellationToken::new();
    let export = CredentialExport {
        profile: &profile,
        timeout: Duration::ZERO,
        cancellation: &cancellation,
    };
    assert!(
        export
            .run(&CredentialRunner { failure: None })
            .unwrap_err()
            .to_string()
            .contains("AWS007")
    );
}
