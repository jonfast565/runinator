//! Real SDK packages execute through the shared preparation and invocation path.
use runinator_models::{
    json,
    packages::{PackageRuntimeSpec, PackageSchemaRequest},
    value::Value,
};
use runinator_package_runtime::{InvocationRequest, InvocationRuntime, PackageInvocationRuntime};
use runinator_platform::cancellation_token::CancellationToken;
use std::{collections::BTreeMap, fs};

#[test]
#[ignore = "requires all selected language toolchains or Docker; RUNINATOR_SDK_LANGUAGES narrows the audit"]
fn sdk_packages_regenerate_and_execute() {
    let languages = std::env::var("RUNINATOR_SDK_LANGUAGES").unwrap_or_else(|_| {
        format!(
            "{},typescript",
            runinator_models::foreign_languages::ForeignLanguage::supported_names()
        )
    });
    let execution = std::env::var("RUNINATOR_SDK_EXECUTION").unwrap_or_else(|_| "host".into());
    let parent = tempfile::tempdir().unwrap();
    for language in languages.split(',').map(str::trim) {
        eprintln!("SDK conformance: {language} ({execution})");
        let directory = parent.path().join(language);
        let files = runinator_package_sdk::scaffold(language, "hello", "tests").unwrap();
        let mut sources = BTreeMap::new();
        for (path, bytes) in files {
            let target = directory.join(&path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, &bytes).unwrap();
            sources.insert(path, String::from_utf8(bytes).unwrap());
        }
        let mut manifest: Value = serde_json::from_str(&sources["runinator-package.json"]).unwrap();
        manifest
            .get_mut("runtime")
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("execution".into(), execution.clone().into());
        let manifest = runinator_package_runtime::regenerate_package_schema(
            &PackageSchemaRequest { manifest, sources },
            &CancellationToken::new(),
        )
        .unwrap_or_else(|error| panic!("{language} schema: {error}"));
        fs::write(
            directory.join("runinator-package.json"),
            manifest.to_string(),
        )
        .unwrap();
        let runtime: PackageRuntimeSpec = manifest["runtime"].decode().unwrap();
        let artifact_dir = parent.path().join(format!("{language}-artifacts"));
        fs::create_dir_all(&artifact_dir).unwrap();
        let events = parent.path().join(format!("{language}-events"));
        fs::create_dir_all(&events).unwrap();
        let mut request = InvocationRequest {
            execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
            package_path: directory,
            handler: manifest["exports"][0]["handler"].as_str().unwrap().into(),
            runtime,
            limits: Default::default(),
            input: json!({"name":"Ada"}),
            context: json!({"request":{"action_name":"sdk-test", "action_function":"greet", "timeout_secs": 900, "artifact_dir":artifact_dir.to_string_lossy(),
                "events_jsonl_path":events.join("events.jsonl").to_string_lossy(), "idempotency_key":"sdk-audit"}}),
            timeout_secs: 900,
        };
        request.limits.timeout_seconds = 900;
        request.limits.network = execution == "container";
        if execution == "container" {
            request.limits.memory_mb = 2048;
            request.limits.tmp_mb = 512;
            request.limits.pids = 256;
        }
        let result = PackageInvocationRuntime
            .invoke(&request, None, CancellationToken::new())
            .unwrap_or_else(|error| panic!("{language} invoke: {error}"));
        assert_eq!(result.output, json!({"message":"Hello Ada"}), "{language}");
        request.input = json!({"name":42});
        let error = PackageInvocationRuntime
            .invoke(&request, None, CancellationToken::new())
            .unwrap_err();
        assert_eq!(
            runinator_platform::errors::error_code_or_unknown(error.as_ref()),
            "FUNC001",
            "{language}: {error}"
        );
        request.input = json!({});
        assert!(
            PackageInvocationRuntime
                .invoke(&request, None, CancellationToken::new())
                .is_err(),
            "{language}: missing input accepted"
        );
    }
}
