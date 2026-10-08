use super::*;

#[derive(Default)]
struct CapturedEvents(std::sync::Mutex<Vec<runinator_models::runs::ProviderExecutionEvent>>);

impl runinator_plugin::provider::ProviderEventSink for CapturedEvents {
    fn emit(&self, event: runinator_models::runs::ProviderExecutionEvent) {
        self.0.lock().unwrap().push(event);
    }
}

#[test]
fn claude_code_defaults_to_opus_five_five_at_medium_effort() {
    assert_eq!(crate::params::default_model(), "claude-opus-5-5");
    assert_eq!(crate::params::default_effort().as_deref(), Some("medium"));
}

#[test]
fn claude_code_advertises_agent_authoring_semantics() {
    let metadata = AiCommandProvider.metadata();
    let action = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "claude_code")
        .unwrap();
    let agent = action.agent.as_ref().unwrap();
    assert_eq!(agent.prompt_parameter, "prompt");
    assert_eq!(agent.response_text_pointer, "/response/result");
}

#[test]
fn codex_advertises_isolated_authentication_and_agent_semantics() {
    let metadata = AiCommandProvider.metadata();
    let action = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "codex")
        .unwrap();
    assert_eq!(
        action
            .credential_scopes
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["codex"]
    );
    assert_eq!(
        action.agent.as_ref().unwrap().response_text_pointer,
        "/response/result"
    );
    assert!(action.authentication.as_ref().unwrap().required);
    assert!(action.authentication.as_ref().unwrap().allow_multiple);
    let api_key = action
        .parameters
        .iter()
        .find(|parameter| parameter.name == "api_key")
        .unwrap();
    assert!(api_key.secret);
    assert_eq!(api_key.credential_injections.len(), 1);
}

#[test]
fn copilot_advertises_profile_local_and_secret_authentication() {
    let metadata = AiCommandProvider.metadata();
    let action = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "copilot")
        .unwrap();
    assert_eq!(action.credential_scopes, ["copilot"]);
    assert_eq!(
        action.agent.as_ref().unwrap().response_text_pointer,
        "/response/result"
    );
    let authentication = action.authentication.as_ref().unwrap();
    assert!(authentication.required);
    assert!(authentication.allow_multiple);
    assert!(
        authentication
            .alternatives
            .contains(&runinator_models::providers::ActionAuthenticationAlternative::LocalMachine)
    );
    let token = action
        .parameters
        .iter()
        .find(|parameter| parameter.name == "token")
        .unwrap();
    assert!(token.secret);
    assert_eq!(token.credential_injections.len(), 1);
}

#[test]
fn removed_shell_command_function_is_rejected() {
    let provider = AiCommandProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai".into(),
        action_function: "execute".into(),
        parameters: json!({
            "command": "cat",
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let result = provider.execute_service(
        request,
        None,
        runinator_platform::cancellation_token::CancellationToken::new(),
    );
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("unsupported ai-command function")
    );
}

#[test]
fn test_claude_code_stub_binary_passes_argv() {
    let provider = AiCommandProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({
            "binary": "/bin/echo",
            "model": "claude-opus-5",
            "output_format": "text",
            "allowed_tools": "Bash Edit Read",
            "permission_mode": "acceptEdits",
            "extra_args": ["--add-dir", "/tmp"],
            "prompt": "hello-world-prompt"
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let result = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .unwrap();
    assert_eq!(result.message.as_deref(), Some("Claude Code completed"));
    let text = result.output_json.unwrap()["response"]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        text.contains("--model"),
        "argv must contain --model: {text}"
    );
    assert!(
        text.contains("claude-opus-5"),
        "argv must contain model name: {text}"
    );
    assert!(
        text.contains("--output-format"),
        "argv must contain --output-format: {text}"
    );
    assert!(
        text.contains("--allowedTools"),
        "argv must contain --allowedTools: {text}"
    );
    assert!(
        text.contains("Bash Edit Read"),
        "argv must contain tool list: {text}"
    );
    assert!(
        text.contains("--permission-mode"),
        "argv must contain --permission-mode: {text}"
    );
    assert!(
        text.contains("acceptEdits"),
        "argv must contain permission mode: {text}"
    );
    assert!(
        text.contains("--add-dir"),
        "argv must contain extra args: {text}"
    );
    assert!(
        text.contains("hello-world-prompt"),
        "argv must contain prompt: {text}"
    );
}

#[test]
fn test_claude_code_nonzero_exit() {
    let provider = AiCommandProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({
            "binary": "/bin/false",
            "prompt": "anything",
            "output_format": "text"
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let result = provider.execute_service(
        request,
        None,
        runinator_platform::cancellation_token::CancellationToken::new(),
    );
    assert!(result.is_err());
}

#[cfg(unix)]
#[test]
fn failed_claude_attempt_still_emits_terminal_usage() {
    use std::sync::Arc;

    // a committed fixture rather than a file this test writes and then executes. closing the
    // write handle first is not enough: a sibling test thread that forks in between inherits the
    // descriptor until it execs, and exec on a file open for writing fails with ETXTBSY, which
    // surfaced as this test failing roughly one workspace run in ten.
    let binary = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/claude_usage_then_failure.sh"
    );

    let provider = AiCommandProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({
            "binary": binary,
            "prompt": "anything",
            "output_format": "json"
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let events = Arc::new(CapturedEvents::default());
    let result = provider.execute_service(
        request,
        Some(events.clone()),
        runinator_platform::cancellation_token::CancellationToken::new(),
    );

    assert!(result.is_err());
    assert!(events.0.lock().unwrap().iter().any(|event| matches!(
        event,
        runinator_models::runs::ProviderExecutionEvent::AiUsage { usage }
            if usage.tokens.input_tokens == 7 && usage.provider_cost_microusd == Some(9)
    )));
}

#[test]
fn test_claude_code_invalid_params_missing_prompt() {
    let provider = AiCommandProvider;
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({
            "binary": "/bin/echo"
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let err = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .err()
        .unwrap();
    assert!(
        err.to_string().contains("prompt"),
        "error should mention missing prompt: {err}"
    );
}

#[test]
fn test_claude_code_json_output_parsed() {
    let provider = AiCommandProvider;
    // /bin/echo prints args plus a newline; we feed valid json as the trailing positional "prompt" and the provider parses it when output_format=json.
    let request = ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({
            "binary": "/bin/echo",
            "model": "claude-opus-5",
            "output_format": "text",
            "prompt": "{\"ok\":true}"
        }),
        timeout_secs: 30,
        artifact_dir: "".into(),
        events_jsonl_path: "".into(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };

    let result = provider
        .execute_service(
            request,
            None,
            runinator_platform::cancellation_token::CancellationToken::new(),
        )
        .unwrap();
    let text = result.output_json.unwrap()["response"]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("{\"ok\":true}"));
}

#[test]
fn an_effort_level_reaches_the_claude_argv_and_omission_uses_the_default() {
    let argv_for = |parameters: runinator_models::value::Value| {
        let request = ProviderExecutionRequest {
            run_id: Some(uuid::Uuid::now_v7()),
            action_name: "ai-command".into(),
            action_function: "claude_code".into(),
            parameters,
            timeout_secs: 30,
            artifact_dir: "".into(),
            events_jsonl_path: "".into(),
            idempotency_key: None,
            workspace_path: None,
            execution_profile: None,
            credential_injections: Default::default(),
        };
        AiCommandProvider
            .execute_service(
                request,
                None,
                runinator_platform::cancellation_token::CancellationToken::new(),
            )
            .unwrap()
            .output_json
            .unwrap()["response"]["text"]
            .as_str()
            .unwrap()
            .to_string()
    };

    let text = argv_for(json!({
        "binary": "/bin/echo",
        "output_format": "text",
        "effort": "medium",
        "prompt": "hello-world-prompt"
    }));
    assert!(
        text.contains("--effort medium"),
        "argv must carry the effort level: {text}"
    );

    // a blank slot is the authoring idiom for no override, so it must not reach the cli
    let text = argv_for(json!({
        "binary": "/bin/echo",
        "output_format": "text",
        "effort": "   ",
        "prompt": "hello-world-prompt"
    }));
    assert!(
        !text.contains("--effort"),
        "a blank effort must not reach the cli: {text}"
    );

    let text = argv_for(json!({
        "binary": "/bin/echo",
        "output_format": "text",
        "prompt": "hello-world-prompt"
    }));
    assert!(
        text.contains("--effort medium"),
        "an omitted effort must use the default level: {text}"
    );
}
