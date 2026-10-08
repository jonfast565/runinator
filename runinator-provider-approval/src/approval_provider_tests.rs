//! approval request defaults, metadata, and parameter errors.

use super::*;
use runinator_models::json;

#[test]
fn test_approval_provider_execution() {
    let provider = ApprovalProvider;
    let request = request(json!({
        "approval_type": "deploy",
        "prompt": "Approve production deployment?"
    }));

    let result = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .unwrap();
    assert_eq!(result.message.unwrap(), "Approval request prepared");
    let output = result.output_json.unwrap();
    assert_eq!(output["approval_type"], "deploy");
    assert_eq!(output["prompt"], "Approve production deployment?");
}

fn request(parameters: Value) -> ProviderExecutionRequest {
    ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "approval".into(),
        action_function: "prepare".into(),
        parameters,
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    }
}

fn execute(parameters: Value) -> Result<TaskExecutionResult, SendableError> {
    ApprovalProvider.execute_service(
        request(parameters),
        None,
        runinator_platform::cancellation_token::CancellationToken::new(),
    )
}

#[test]
fn missing_and_null_parameters_use_advertised_defaults() {
    let metadata = ApprovalProvider.metadata();
    for parameters in [json!({}), json!({"approval_type": null, "prompt": null})] {
        let result = execute(parameters).unwrap();
        let output = result.output_json.unwrap();
        assert_eq!(output["approval_type"], "generic");
        assert_eq!(output["prompt"], "Approval required");
        assert_eq!(output["metadata"], json!({}));
        for parameter in &metadata.actions[0].parameters {
            assert_eq!(
                Some(&output[parameter.name.as_str()]),
                parameter.default_value.as_ref()
            );
        }
        assert!(result.chunks.is_empty());
        assert!(result.artifacts.is_empty());
    }
}

#[test]
fn explicit_empty_strings_and_extra_metadata_are_preserved() {
    let metadata = json!({
        "nested": {"values": [null, true, 42, "text"]},
        "metadata": {"original": "value"}
    });
    let output = execute(json!({
        "approval_type": "",
        "prompt": "",
        "nested": metadata["nested"],
        "metadata": metadata["metadata"]
    }))
    .unwrap()
    .output_json
    .unwrap();
    assert_eq!(
        output,
        json!({"approval_type": "", "prompt": "", "metadata": metadata})
    );
}

#[test]
fn invalid_parameters_keep_the_approval_error_contract() {
    for parameters in [
        json!(null),
        json!([]),
        json!({"approval_type": 42}),
        json!({"prompt": false}),
    ] {
        let error = execute(parameters).unwrap_err();
        let runtime_error = error
            .downcast_ref::<runinator_platform::errors::RuntimeError>()
            .unwrap();
        assert_eq!(runtime_error.numbered_code(), Some("APPROVAL001"));
        assert!(
            error
                .to_string()
                .starts_with("approval.invalid_params: APPROVAL001 - Invalid parameters: ")
        );
    }
}
