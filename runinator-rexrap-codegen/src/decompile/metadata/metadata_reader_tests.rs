//! portable authored metadata boundaries.
use super::*;

#[test]
fn portable_metadata_excludes_owned_keys_only_at_the_top_level() {
    let metadata = runinator_models::json!({
        "workspace": "runtime",
        "rexrap": { "types": {} },
        "namespace": "internal",
        "triggers": [],
        "vendor": { "workspace": "authored", "rexrap": true },
        "description": "keep"
    });
    assert_eq!(
        Value::Object(MetadataReader::new(&metadata).portable()),
        runinator_models::json!({
            "vendor": { "workspace": "authored", "rexrap": true },
            "description": "keep"
        })
    );
}

#[test]
fn non_object_metadata_has_no_portable_entries() {
    for metadata in [Value::Null, Value::from("legacy"), Value::Array(vec![])] {
        assert!(MetadataReader::new(&metadata).portable().is_empty());
    }
}
