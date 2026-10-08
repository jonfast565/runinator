//! action preparation preserves argument order, input serialization, and validation.
use super::*;

fn request(action: &str, parameters: Value) -> ProviderExecutionRequest {
    ProviderExecutionRequest {
        run_id: None,
        action_name: "github_cli".into(),
        action_function: action.into(),
        parameters: serde_json::from_value(parameters).unwrap(),
        timeout_secs: 3,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    }
}

#[test]
fn rest_arguments_and_body_keep_their_order() {
    let request = request(
        "api",
        serde_json::json!({
            "endpoint": "repos/owner/repo/issues",
            "method": " patch ",
            "headers": {"Z": "last", "A": "first"},
            "hostname": " github.example ",
            "paginate": true,
            "body": {"title": "updated"}
        }),
    );
    let (args, input) = action_command(&request).unwrap();
    assert_eq!(
        args,
        [
            "api",
            "repos/owner/repo/issues",
            "--method",
            "PATCH",
            "--header",
            "A: first",
            "--header",
            "Z: last",
            "--hostname",
            " github.example ",
            "--paginate",
            "--slurp",
            "--input",
            "-"
        ]
    );
    assert_eq!(input.unwrap(), br#"{"title":"updated"}"#);
}

#[test]
fn rest_defaults_do_not_add_input_or_blank_hostname() {
    let (args, input) = action_command(&request(
        "api",
        serde_json::json!({
            "endpoint": "user", "hostname": " \t "
        }),
    ))
    .unwrap();
    assert_eq!(args, ["api", "user", "--method", "GET"]);
    assert!(input.is_none());
}

#[test]
fn graphql_serializes_variables_and_appends_hostname_after_input() {
    let (args, input) = action_command(&request(
        "graphql",
        serde_json::json!({
            "query": "query($count: Int!) { viewer { login } }",
            "variables": {"count": 2, "flag": true},
            "hostname": "github.example"
        }),
    ))
    .unwrap();
    assert_eq!(
        args,
        [
            "api",
            "graphql",
            "--input",
            "-",
            "--hostname",
            "github.example"
        ]
    );
    let body: Value = serde_json::from_slice(&input.unwrap()).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "query": "query($count: Int!) { viewer { login } }",
            "variables": {"count": 2, "flag": true}
        })
    );
    let (_, input) = action_command(&request(
        "graphql",
        serde_json::json!({"query": "query {}"}),
    ))
    .unwrap();
    let body: Value = serde_json::from_slice(&input.unwrap()).unwrap();
    assert_eq!(body["variables"], serde_json::json!({}));
}

#[test]
fn run_preserves_arguments_without_stdin() {
    let (args, input) = action_command(&request(
        "run",
        serde_json::json!({
            "args": ["pr", "list", "--json", "number,title"]
        }),
    ))
    .unwrap();
    assert_eq!(args, ["pr", "list", "--json", "number,title"]);
    assert!(input.is_none());
}

#[test]
fn invalid_actions_keep_their_error_descriptors() {
    for (action, parameters, descriptor) in [
        (
            "api",
            serde_json::json!({"endpoint": "user", "method": "HEAD"}),
            errors::INVALID_PARAMS,
        ),
        (
            "run",
            serde_json::json!({"args": []}),
            errors::INVALID_PARAMS,
        ),
        (
            "run",
            serde_json::json!({"args": ["auth", "token"]}),
            errors::COMMAND_REJECTED,
        ),
        ("graphql", serde_json::json!({}), errors::INVALID_PARAMS),
        ("unknown", serde_json::json!({}), errors::UNSUPPORTED_ACTION),
    ] {
        let error = action_command(&request(action, parameters)).unwrap_err();
        assert!(error.to_string().contains(descriptor.code), "{error}");
    }
}
