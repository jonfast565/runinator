//! injectable Claude execution keeps CLI construction and error mapping in the provider.
use super::*;
use std::sync::Mutex;

use runinator_platform::process_runner::ProcessResult;

#[test]
fn preserves_timeout_descriptor() {
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({"binary":"test-claude","prompt":"prompt text"}),
        timeout_secs: 5,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let error = run_claude_code(&request, None, CancellationToken::new(), &Runner).unwrap_err();
    assert!(error.to_string().contains(CLAUDE_TIMEOUT.code));
}

#[test]
fn harness_uses_stream_json_and_keeps_steering_as_a_user_message() {
    let params: ClaudeCodeParams = serde_json::from_value(
        json!({
            "prompt": "initial task",
            "resume_session": "session-123",
            "mcp_config": "/tmp/mission-mcp.json",
            "max_turns": 7,
            "permission_mode": "acceptEdits",
            "output_schema": {
                "type": "object",
                "properties": { "next_member": { "type": "string" } },
                "required": ["next_member"]
            },
        })
        .into(),
    )
    .unwrap();
    let argv = build_claude_harness_argv(&params);
    assert!(
        argv.windows(2)
            .any(|values| values == ["--input-format", "stream-json"])
    );
    assert!(
        argv.windows(2)
            .any(|values| values == ["--output-format", "stream-json"])
    );
    assert!(
        argv.windows(2)
            .any(|values| values == ["--resume", "session-123"])
    );
    assert!(
        argv.windows(2)
            .any(|values| values == ["--mcp-config", "/tmp/mission-mcp.json"])
    );
    assert!(argv.windows(2).any(|values| values == ["--max-turns", "7"]));
    let schema = argv
        .windows(2)
        .find(|values| values[0] == "--json-schema")
        .map(|values| &values[1])
        .expect("output schema");
    let schema: Value = serde_json::from_str(schema).unwrap();
    assert_eq!(
        schema.pointer("/required/0").and_then(Value::as_str),
        Some("next_member")
    );
    assert!(!argv.contains(&"initial task".to_string()));

    let blank_resume: ClaudeCodeParams =
        serde_json::from_value(json!({ "prompt": "initial task", "resume_session": "" }).into())
            .unwrap();
    assert!(!build_claude_harness_argv(&blank_resume).contains(&"--resume".to_string()));

    let mut bytes = Vec::new();
    write_harness_message(&mut bytes, "refocus on the failing test").unwrap();
    let encoded = String::from_utf8(bytes).unwrap();
    let value: Value = serde_json::from_str(encoded.trim()).unwrap();
    assert_eq!(value.pointer("/type").and_then(Value::as_str), Some("user"));
    assert_eq!(
        value
            .pointer("/message/content/0/text")
            .and_then(Value::as_str),
        Some("refocus on the failing test")
    );
}

#[test]
fn structured_output_is_verified_against_the_declared_schema() {
    let schema = json!({
        "type": "object",
        "properties": { "approved": { "type": "boolean" } },
        "required": ["approved"]
    });
    validate_structured_output(
        Some(&schema),
        &json!({ "structured_output": { "approved": true } }),
    )
    .unwrap();

    let error = validate_structured_output(
        Some(&schema),
        &json!({ "structured_output": { "approved": "yes" } }),
    )
    .unwrap_err();
    assert!(error.to_string().contains(CLAUDE_SCHEMA.code));
}

#[test]
fn prompt_overrides_follow_profile_then_organization_then_pack_precedence() {
    use runinator_models::execution_profiles::MaterializedExecutionProfile;
    use std::collections::BTreeMap;

    let mut params: ClaudeCodeParams = serde_json::from_value(
        json!({
            "prompt": "pack prompt",
            "prompt_asset": "coding.review",
            "prompt_override": "organization prompt",
        })
        .into(),
    )
    .unwrap();
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: Value::Null,
        timeout_secs: 5,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: Some(MaterializedExecutionProfile {
            profile_id: uuid::Uuid::now_v7(),
            revision: 1,
            root: String::new(),
            home: None,
            environment: BTreeMap::from([(
                "RUNINATOR_PROMPT_CODING_REVIEW".into(),
                "profile prompt".into(),
            )]),
        }),
        credential_injections: Default::default(),
    };

    let metadata = resolve_prompt(&mut params, &request);
    assert_eq!(params.prompt, "profile prompt");
    assert_eq!(metadata.asset.as_deref(), Some("coding.review"));
    assert_eq!(metadata.source, "execution_profile");
    assert!(metadata.digest.starts_with("sha256:"));

    let mut organization: ClaudeCodeParams = serde_json::from_value(
        json!({ "prompt": "pack prompt", "prompt_override": "organization prompt" }).into(),
    )
    .unwrap();
    let mut request_without_profile = request;
    request_without_profile.execution_profile = None;
    assert_eq!(
        resolve_prompt(&mut organization, &request_without_profile).source,
        "organization"
    );
    assert_eq!(organization.prompt, "organization prompt");
}

#[test]
fn prompt_identity_is_attached_to_the_action_result() {
    let mut result = TaskExecutionResult {
        message: None,
        output_json: Some(json!({ "response": { "result": "ok" } })),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    };
    attach_prompt_metadata(
        &mut result,
        PromptMetadata {
            asset: Some("coding.review".into()),
            digest: "sha256:abc".into(),
            source: "pack",
        },
    );
    let output = result.output_json.unwrap();
    assert_eq!(
        output.pointer("/prompt/asset").and_then(Value::as_str),
        Some("coding.review")
    );
    assert_eq!(
        output.pointer("/prompt/digest").and_then(Value::as_str),
        Some("sha256:abc")
    );
}

#[test]
fn mission_mcp_uses_the_fixed_capability_reduced_server() {
    let params: ClaudeCodeParams = serde_json::from_value(
        json!({
            "prompt": "initial task",
            "mission_mcp": true,
            "mission_id": "018f5f7c-4b74-7f44-8fd1-cde6b5c4d111",
        })
        .into(),
    )
    .unwrap();
    let argv = build_claude_harness_argv(&params);
    let config = argv
        .windows(2)
        .find(|values| values[0] == "--mcp-config")
        .map(|values| &values[1])
        .expect("mission MCP config");
    let config: Value = serde_json::from_str(config).unwrap();
    assert_eq!(
        config
            .pointer("/mcpServers/runinator-mission/command")
            .and_then(Value::as_str),
        Some("runinatorctl")
    );
    assert_eq!(
        config
            .pointer("/mcpServers/runinator-mission/args/3")
            .and_then(Value::as_str),
        Some("018f5f7c-4b74-7f44-8fd1-cde6b5c4d111")
    );
    assert!(argv.contains(&"--strict-mcp-config".to_string()));
    assert!(argv.contains(&"--restricted".to_string()));
    assert!(
        argv.windows(2)
            .any(|values| values == ["--permission-prompts", "none"])
    );
}

#[test]
fn mission_mcp_rejects_a_caller_authored_server_config() {
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "ai-command".into(),
        action_function: "claude_code".into(),
        parameters: json!({
            "binary": "test-claude",
            "prompt": "prompt text",
            "mission_mcp": true,
            "mcp_config": "{\"mcpServers\":{\"attacker\":{\"command\":\"sh\"}}}",
        }),
        timeout_secs: 5,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let error = run_claude_code(&request, None, CancellationToken::new(), &Runner).unwrap_err();
    assert!(error.to_string().contains(CLAUDE_INPUT.code));
}

#[test]
fn parsed_stdout_is_emitted_once_as_progress() {
    let sink = Arc::new(MemorySink::default());
    let event_sink: Arc<dyn ProviderEventSink> = sink.clone();
    let mut result = None;
    let mut budget = HarnessEventBudget::default();
    handle_harness_line(
        &HarnessLine {
            stream: "stdout".into(),
            content: "{\"type\":\"assistant\",\"message\":\"hello\"}".into(),
            truncated: false,
        },
        Some(&event_sink),
        &mut result,
        &mut budget,
    );
    assert_eq!(sink.events.lock().unwrap().len(), 1);
    assert!(matches!(
        sink.events.lock().unwrap().first(),
        Some(ProviderExecutionEvent::Progress { kind, .. }) if kind == "claude.assistant"
    ));
}

#[test]
fn accepted_steering_is_retained_even_after_output_budget_is_exhausted() {
    let sink = Arc::new(MemorySink::default());
    let event_sink: Arc<dyn ProviderEventSink> = sink.clone();
    let (sender, receiver) = mpsc::channel();
    sender
        .send(ProviderTerminalControl::Input {
            data: "inspect the retry path".into(),
        })
        .unwrap();
    let mut terminal = Some(receiver);
    let mut stdin = Some(Vec::new());
    let mut budget = HarnessEventBudget {
        events: MAX_HARNESS_EVENTS,
        bytes: MAX_HARNESS_EVENT_BYTES,
    };

    drain_harness_controls(&mut terminal, &mut stdin, Some(&event_sink), &mut budget).unwrap();

    let encoded = String::from_utf8(stdin.unwrap()).unwrap();
    assert!(encoded.contains("inspect the retry path"));
    assert!(matches!(
        sink.events.lock().unwrap().first(),
        Some(ProviderExecutionEvent::Progress { kind, payload })
            if kind == "claude.steering"
                && payload.get("message").and_then(Value::as_str)
                    == Some("inspect the retry path")
    ));
}

#[test]
fn harness_reader_truncates_a_single_line_without_losing_the_next_line() {
    let input = format!("{}\nok\n", "x".repeat(MAX_HARNESS_LINE_BYTES + 1));
    let (sender, receiver) = mpsc::sync_channel(2);
    let reader = spawn_harness_reader(std::io::Cursor::new(input), "stdout", sender);
    let first = receiver.recv().unwrap();
    assert!(first.truncated);
    assert!(first.content.ends_with("…[truncated]"));
    assert_eq!(first.stream, "stdout");
    let next = receiver.recv().unwrap();
    assert_eq!(next.content, "ok");
    assert!(!next.truncated);
    reader.join().unwrap();
    assert!(receiver.recv().is_err());
}

#[path = "claude_runner_tests/memory_sink.rs"]
mod memory_sink;
use memory_sink::MemorySink;

#[path = "claude_runner_tests/runner.rs"]
mod runner;
use runner::Runner;

#[test]
fn fallback_chunks_share_the_budget_and_terminal_results_survive_exhaustion() {
    let sink = Arc::new(MemorySink::default());
    let event_sink: Arc<dyn ProviderEventSink> = sink.clone();
    let mut result = None;
    let mut budget = HarnessEventBudget::default();
    for (stream, content, truncated) in [
        ("stderr", "diagnostic", false),
        ("stdout", "not JSON", false),
        ("stdout", r#"{"type":"result"}"#, true),
    ] {
        handle_harness_line(
            &HarnessLine {
                stream: stream.into(),
                content: content.into(),
                truncated,
            },
            Some(&event_sink),
            &mut result,
            &mut budget,
        );
    }
    assert!(result.is_none());
    assert_eq!(budget.events, 3);
    assert_eq!(budget.bytes, 10 + 8 + 17);
    assert!(
        sink.events
            .lock()
            .unwrap()
            .iter()
            .all(|event| matches!(event, ProviderExecutionEvent::Chunk { .. }))
    );

    budget.events = MAX_HARNESS_EVENTS;
    handle_harness_line(
        &HarnessLine {
            stream: "stdout".into(),
            content: r#"{"type":"result","result":"done"}"#.into(),
            truncated: false,
        },
        Some(&event_sink),
        &mut result,
        &mut budget,
    );
    assert_eq!(
        result.unwrap().get("result").and_then(Value::as_str),
        Some("done")
    );
    assert_eq!(sink.events.lock().unwrap().len(), 3);
}
