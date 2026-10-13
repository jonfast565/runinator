use super::CodePackages;
use runinator_models::{json, packages::PackageSchemaRequest};
use std::collections::BTreeMap;

#[tokio::test]
async fn source_contracts_regenerate_both_projections_and_only_python_receives_sdk_files() {
    for runtime in ["py3.14.7", "rust1.98.1", "js24", "bash", "custom"] {
        let result = CodePackages::<()>::regenerate_schema(PackageSchemaRequest {
            manifest: json!({"name": "schema-test", "runtime": {"runtime": runtime, "execution": "host", "command": ["custom"]}, "exports": [{"name":"answer", "handler":"entry", "input":"stale"}]}),
            sources: BTreeMap::from([("runinator-api.source".into(), "// @runinator {\"name\":\"answer\",\"input\":{},\"output\":{\"value\":\"integer\"}}".into())]),
        }).await.unwrap();
        assert_eq!(
            result
                .manifest
                .pointer("/exports/0/output/0/type/type")
                .unwrap()
                .as_str(),
            Some("integer")
        );
        assert_eq!(
            result
                .manifest
                .pointer("/provider/actions/0/results/0/type/type")
                .unwrap()
                .as_str(),
            Some("integer")
        );
        assert_eq!(!result.sdk_sources.is_empty(), runtime.starts_with("py"));
    }
}
