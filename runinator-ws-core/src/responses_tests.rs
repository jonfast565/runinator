use super::*;
struct Unserializable;
impl serde::Serialize for Unserializable {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("cannot serialize"))
    }
}
#[test]
fn success_and_serialization_errors_share_the_canonical_envelope() {
    let (status, Json(response)) = json_success(&serde_json::json!({"ok": true}));
    assert_eq!(status, StatusCode::OK);
    assert!(matches!(response, ApiResponse::JsonValue(_)));
    let (status, Json(response)) = json_success(&Unserializable);
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(matches!(response, ApiResponse::ApiError(_)));
}
