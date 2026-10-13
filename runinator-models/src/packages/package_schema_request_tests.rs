use super::*;

fn request() -> PackageSchemaRequest {
    PackageSchemaRequest {
        manifest: crate::json!({"name": "tools", "namespace": "examples",
            "runtime": {"runtime": "python3.14.7", "execution": "host"},
            "exports": [{"name": "answer", "handler": "actions.answer", "input": "outdated schema"}]}),
        sources: BTreeMap::from([("actions.py".into(), "def answer() -> None: pass".into())]),
    }
}

#[test]
fn regeneration_accepts_stale_schemas_but_requires_valid_identity_and_runtime() {
    let value = request();
    value.validate().unwrap();
    let mut invalid = value.clone();
    *invalid.manifest.get_mut("name").unwrap() = Value::from("invalid name");
    assert!(invalid.validate().is_err());
    let mut invalid = value;
    *invalid
        .manifest
        .get_mut("runtime")
        .unwrap()
        .get_mut("runtime")
        .unwrap() = Value::from("rust1.98.1");
    invalid.validate().unwrap();
}

#[test]
fn sources_are_relative_bounded_text() {
    for path in [
        "/actions.py",
        "../actions.py",
        "src/../actions.py",
        "src\\actions.py",
        "src//actions.py",
        "C:actions.rs",
        "src/\0.rs",
    ] {
        let mut invalid = request();
        invalid.sources = BTreeMap::from([(path.into(), "text".into())]);
        assert!(invalid.validate().is_err(), "{path}");
    }
    let mut oversized = request();
    oversized
        .sources
        .insert("actions.py".into(), "x".repeat(2 * 1024 * 1024 + 1));
    assert!(oversized.validate().is_err());
}
