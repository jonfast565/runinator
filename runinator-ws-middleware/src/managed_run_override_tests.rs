//! Managed-run authorization, validation, and duplicate gating.
use super::*;

#[tokio::test]
async fn rejected_requests_do_not_record_audit_intents() {
    let admin = AuthContext::local_owner();
    let mut member = admin.clone();
    member.platform_role = None;
    let request = ManagedRunOverrideRequest {
        reason: Some("maintenance".into()),
        idempotency_key: Some("once".into()),
    };
    for target in ["workflow", "pipeline"] {
        let result =
            authorize_managed_run_override(&member, target, Some(&request), |_, _| async {
                panic!("unauthorized audit")
            })
            .await;
        assert_eq!(result.unwrap_err().0, StatusCode::FORBIDDEN);
        let result = authorize_managed_run_override(&admin, target, None, |_, _| async {
            panic!("unvalidated audit")
        })
        .await;
        assert_eq!(result.unwrap_err().0, StatusCode::BAD_REQUEST);
        for request in [
            ManagedRunOverrideRequest {
                reason: Some(" ".into()),
                idempotency_key: Some("key".into()),
            },
            ManagedRunOverrideRequest {
                reason: Some("reason".into()),
                idempotency_key: Some(" ".into()),
            },
            ManagedRunOverrideRequest {
                reason: Some("reason".into()),
                idempotency_key: Some("k".repeat(1000)),
            },
        ] {
            let result =
                authorize_managed_run_override(&admin, target, Some(&request), |_, _| async {
                    panic!("invalid audit")
                })
                .await;
            assert_eq!(result.unwrap_err().0, StatusCode::BAD_REQUEST);
        }
    }
}

#[tokio::test]
async fn valid_requests_are_trimmed_and_duplicates_are_conflicts() {
    let request = ManagedRunOverrideRequest {
        reason: Some(" maintenance ".into()),
        idempotency_key: Some(" once ".into()),
    };
    for applied in [true, false] {
        let result = authorize_managed_run_override(
            &AuthContext::local_owner(),
            "workflow",
            Some(&request),
            |reason, key| async move {
                assert_eq!(reason, "maintenance");
                assert_eq!(key, "once");
                Ok(applied)
            },
        )
        .await;
        if applied {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().0, StatusCode::CONFLICT);
        }
    }
    let result = authorize_managed_run_override(
        &AuthContext::local_owner(),
        "pipeline",
        Some(&request),
        |_, _| async { Err(runinator_ws_core::responses::api_error("store failure")) },
    )
    .await;
    assert_eq!(result.unwrap_err().0, StatusCode::INTERNAL_SERVER_ERROR);
}
