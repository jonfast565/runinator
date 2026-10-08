use super::*;
use runinator_models::types::RuninatorType;

#[test]
fn dynamo_choices_are_published_as_enums() {
    let metadata = AwsProvider.metadata();
    let action = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "dynamo_dump")
        .expect("dynamo_dump action metadata");

    for (name, expected) in [
        (
            "query_type",
            vec![json!("query").into(), json!("partiql").into()],
        ),
        ("format", vec![json!("excel").into(), json!("csv").into()]),
    ] {
        let parameter = action
            .parameters
            .iter()
            .find(|parameter| parameter.name == name)
            .unwrap_or_else(|| panic!("{name} parameter metadata"));
        assert_eq!(parameter.ty, RuninatorType::Enum(expected));
    }
}

#[test]
fn cancellation_stops_before_parameters_credentials_or_network_are_touched() {
    let token = runinator_platform::cancellation_token::CancellationToken::new();
    token.cancel();
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "test".into(),
        action_function: "dynamo_dump".into(),
        parameters: runinator_models::json!({}),
        timeout_secs: 2,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    assert!(
        AwsProvider
            .execute_service(request, None, token)
            .unwrap_err()
            .to_string()
            .contains("AWS006")
    );
}
