//! ingress control query scope validation and wire compatibility.

use super::*;

fn query(value: serde_json::Value) -> ControlQuery {
    serde_json::from_value(value).unwrap()
}

#[test]
fn omitted_scope_remains_an_unfiltered_query() {
    assert_eq!(query(serde_json::json!({})).scope().unwrap(), None);
}

#[test]
fn exact_scopes_preserve_kind_and_id() {
    assert_eq!(
        query(serde_json::json!({"scope_kind": "platform"}))
            .scope()
            .unwrap(),
        Some(ScopeRef::PLATFORM),
    );
    let id = Uuid::from_u128(1);
    for (name, kind) in [
        ("organization", ScopeKind::Organization),
        ("team", ScopeKind::Team),
        ("user", ScopeKind::User),
    ] {
        let query = query(serde_json::json!({"scope_kind": name, "scope_id": id}));
        assert_eq!(query.scope().unwrap(), ScopeRef::new(kind, Some(id)));
    }
}

#[test]
fn scope_id_without_kind_keeps_its_distinct_error() {
    let query = query(serde_json::json!({"scope_id": Uuid::from_u128(1)}));
    assert_eq!(
        query.scope().unwrap_err(),
        "scope_kind is required with scope_id"
    );
}

#[test]
fn invalid_scope_pairs_keep_the_scope_error() {
    let error = "platform scope must omit scope_id; organization/team/user scope must include it";
    let query = query(serde_json::json!({
        "scope_kind": "platform", "scope_id": Uuid::from_u128(1)
    }));
    assert_eq!(query.scope().unwrap_err(), error);
    for name in ["organization", "team", "user"] {
        assert_eq!(
            self::query(serde_json::json!({"scope_kind": name}))
                .scope()
                .unwrap_err(),
            error,
        );
    }
}
