use super::*;
use crate::ApiError;

#[test]
fn response_classification_preserves_auth_scope_and_conflicts() {
    for status in [401, 403, 404, 409, 500, 503] {
        let error = CapabilityError::from(ApiError::Http {
            status: reqwest::StatusCode::from_u16(status).unwrap(),
            url: "http://example.test/scoped".parse().unwrap(),
            message: "scoped failure".into(),
        });
        assert_eq!(error.status, Some(status));
        assert_eq!(error.message, "scoped failure");
        assert_eq!(error.is_transient(), status >= 500);
    }
}

#[test]
fn circuit_retry_hint_survives_the_transport_boundary() {
    let error = CapabilityError::from(ApiError::CircuitOpen {
        target: "control".into(),
        retry_after_seconds: 30,
    });
    assert!(error.is_transient());
    assert_eq!(error.retry_after_seconds, Some(30));
    assert_eq!(error.status, None);
}
