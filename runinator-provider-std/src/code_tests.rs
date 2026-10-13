//! Runtime configuration validation contracts.
use super::*;
use runinator_models::json;

#[test]
fn executable_is_optional_but_present_values_must_be_non_empty_strings() {
    assert_eq!(optional_executable(None).unwrap(), None);
    assert_eq!(optional_executable(json!({}).as_object()).unwrap(), None);
    assert_eq!(
        optional_executable(json!({ "executable": "  custom compiler  " }).as_object()).unwrap(),
        Some("custom compiler".into())
    );
    for value in [Value::Null, json!(42), json!(" \t ")] {
        let toolchain = json!({ "executable": value });
        let error = optional_executable(toolchain.as_object()).unwrap_err();
        assert_eq!(
            error.to_string(),
            INVALID_CODE
                .error("runtime.toolchain.executable must be a non-empty string")
                .to_string()
        );
    }
}

#[test]
fn limits_keep_defaults_and_validate_in_declaration_order() {
    let absent = RuntimeLimits::parse(None).unwrap();
    let empty = RuntimeLimits::parse(Some(&json!({}))).unwrap();
    assert_eq!(absent.memory_mb, 2048);
    assert_eq!(empty.cpu_millis, 2000);
    assert_eq!(empty.pids, 256);
    assert_eq!(empty.tmpfs_mb, 512);
    assert_eq!(empty.max_output_bytes, 1024 * 1024);

    let error = RuntimeLimits::parse(Some(&json!({
        "memory_mb": 0, "cpu_millis": -1, "pids": "invalid"
    })))
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        INVALID_CODE
            .error("runtime.limits.memory_mb must be a positive integer")
            .to_string()
    );
    assert!(RuntimeLimits::parse(Some(&Value::Null)).is_err());
}

#[test]
fn reserved_environment_names_are_rejected_before_their_values() {
    let error = parse_environment(Some(&json!({ "RUNINATOR_OUTPUT": 42 }))).unwrap_err();
    assert_eq!(
        error.to_string(),
        INVALID_CODE
            .error("runtime.environment cannot override reserved variable 'RUNINATOR_OUTPUT'")
            .to_string()
    );
}

#[test]
fn network_configuration_preserves_the_declared_container_policy() {
    for (runtime, expected) in [
        (json!({"image":"python:3.14.7"}), Some(true)),
        (
            json!({"image":"python:3.14.7","network":false}),
            Some(false),
        ),
        (json!({"image":"python:3.14.7","network":"false"}), None),
    ] {
        let request = ProviderExecutionRequest {
            run_id: None,
            action_name: "std".into(),
            action_function: "code".into(),
            parameters: json!({"runtime":runtime}),
            timeout_secs: 30,
            artifact_dir: String::new(),
            events_jsonl_path: String::new(),
            idempotency_key: None,
            workspace_path: None,
            execution_profile: None,
            credential_injections: Default::default(),
        };
        let result = runtime_param(&request);
        if let Some(network) = expected {
            assert_eq!(result.unwrap().network, network);
        } else {
            assert!(
                result
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("runtime.network must be a boolean")
            );
        }
    }
}
