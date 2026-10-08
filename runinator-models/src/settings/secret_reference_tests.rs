use super::*;

#[test]
fn parses_pinned_and_unpinned_encoded_paths() {
    let id = Uuid::new_v4();
    let reference =
        SecretReference::parse(&format!("secret+uuid://{id}/acme.shared/api%2Ftoken")).unwrap();
    assert_eq!(reference.id, Some(id));
    assert_eq!(reference.scope, "acme.shared");
    assert_eq!(reference.name, "api/token");
    let reference = SecretReference::parse("secret://caf%C3%A9/token").unwrap();
    assert_eq!(reference.id, None);
    assert_eq!(reference.scope, "café");
}

#[test]
fn ignores_malformed_references() {
    for raw in [
        "secret+uuid://invalid/scope/name",
        "secret:///name",
        "secret://scope/",
        "secret://scope",
        "https://scope/name",
    ] {
        assert!(SecretReference::parse(raw).is_none(), "{raw}");
    }
}
