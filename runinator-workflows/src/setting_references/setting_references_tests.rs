use super::*;

#[test]
fn collects_authored_paths_and_excludes_admission_metadata() {
    let value = serde_json::json!({"nodes": [{"secret": "secret://caf%C3%A9/api%2Ftoken", "nested": [{"$ref": {"config": ["scope", "name", "field"]}}]}], "bad": "secret+uuid://invalid/scope/name", "artifact_refs": {"ignored": "secret://metadata/name"}});
    let mut paths = std::collections::BTreeSet::new();
    collect_setting_paths(&value, &mut paths);
    assert_eq!(
        paths,
        [
            (SettingKind::Secret, "café".into(), "api/token".into()),
            (SettingKind::Config, "scope".into(), "name".into())
        ]
        .into()
    );
}
