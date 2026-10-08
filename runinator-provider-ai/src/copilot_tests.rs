//! GitHub Copilot CLI parsing, validation, and persistence tests.

use super::*;

fn request(workspace_path: Option<String>, parameters: Value) -> ProviderExecutionRequest {
    ProviderExecutionRequest {
        run_id: Some(uuid::Uuid::now_v7()),
        action_name: "ai-command".into(),
        action_function: "copilot".into(),
        parameters,
        timeout_secs: 30,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path,
        execution_profile: None,
        credential_injections: Default::default(),
    }
}

#[test]
fn parses_final_message_session_and_usage() {
    let parsed = parse_jsonl(
        r#"{"type":"assistant.message_delta","data":{"content":"do"}}
{"type":"assistant.message","data":{"content":"done"}}
{"type":"result","sessionId":"session-1","usage":{"inputTokens":4,"outputTokens":2}}"#,
        None,
    )
    .unwrap();
    assert_eq!(parsed.result, "done");
    assert_eq!(parsed.session_id.as_deref(), Some("session-1"));
    assert_eq!(
        parsed.usage.get("outputTokens").and_then(Value::as_u64),
        Some(2)
    );
}

#[test]
fn requires_a_final_assistant_message() {
    let error = parse_jsonl(r#"{"type":"result","sessionId":"session-1"}"#, None).unwrap_err();
    assert!(error.to_string().contains("without an assistant message"));
}

#[test]
fn harness_requires_an_explicit_tool_allowlist() {
    let request = request(None, json!({ "prompt": "test", "harnessed": true }));
    let params: CopilotParams = serde_json::from_value(request.parameters.clone().into()).unwrap();
    let error = validate_params(&params, &request).unwrap_err();
    assert!(error.to_string().contains("allow_tools"));
}

#[test]
fn permission_flags_are_native_and_scoped() {
    let params: CopilotParams = serde_json::from_value(
        json!({
            "prompt": "test",
            "allow_tools": ["read", "shell(git:*)"],
            "allow_urls": ["github.com"],
            "available_tools": ["view", "bash"],
        })
        .into(),
    )
    .unwrap();
    let args = common_args(&params, false);
    assert!(args.contains(&"--allow-tool=read".into()));
    assert!(args.contains(&"--allow-tool=shell(git:*)".into()));
    assert!(args.contains(&"--allow-url=github.com".into()));
    assert!(args.contains(&"--available-tools=view,bash".into()));
    assert!(args.contains(&"--no-remote".into()));
    assert!(args.contains(&"--secret-env-vars=COPILOT_GITHUB_TOKEN,GH_TOKEN,GITHUB_TOKEN".into()));
    assert!(!args.iter().any(|arg| arg == "--allow-all"));

    let acp_args = common_args(&params, true);
    assert!(acp_args.contains(&"--allow-tool=url(github.com)".into()));
    assert!(!acp_args.contains(&"--allow-url=github.com".into()));
}

#[test]
fn mission_mcp_is_auto_approved_without_allowing_every_tool() {
    let params: CopilotParams = serde_json::from_value(
        json!({
            "prompt": "test",
            "mission_mcp": true,
            "mission_id": uuid::Uuid::now_v7().to_string(),
        })
        .into(),
    )
    .unwrap();
    let args = common_args(&params, true);
    assert!(args.contains(&"--allow-tool=runinator-mission".into()));
    assert!(!args.iter().any(|arg| arg == "--allow-all-tools"));
}

#[test]
fn harness_completes_against_an_acp_fixture() {
    let workspace = tempfile::tempdir().unwrap();
    fs::create_dir(workspace.path().join(".git")).unwrap();
    let binary = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/copilot_acp.sh")
        .to_string_lossy()
        .into_owned();
    let request = request(
        Some(workspace.path().to_string_lossy().into_owned()),
        json!({
            "binary": binary,
            "prompt": "complete the fixture",
            "harnessed": true,
            "allow_tools": ["read"],
            "session_slot": "fixture",
        }),
    );
    let result = run_copilot(
        &request,
        None,
        CancellationToken::new(),
        &runinator_platform::process_runner::NativeProcessRunner,
    )
    .unwrap();
    let output = result.output_json.unwrap();
    assert_eq!(
        output.pointer("/response/result").and_then(Value::as_str),
        Some("fixture response")
    );
    assert_eq!(
        output
            .pointer("/harness/session_id")
            .and_then(Value::as_str),
        Some("fixture-session")
    );
}

#[test]
fn harness_denies_an_unexpected_permission_request() {
    let workspace = tempfile::tempdir().unwrap();
    fs::create_dir(workspace.path().join(".git")).unwrap();
    let binary = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/copilot_acp_permission.sh")
        .to_string_lossy()
        .into_owned();
    let request = request(
        Some(workspace.path().to_string_lossy().into_owned()),
        json!({
            "binary": binary,
            "prompt": "request an unapproved tool",
            "harnessed": true,
            "allow_tools": ["read"],
        }),
    );
    let result = run_copilot(
        &request,
        None,
        CancellationToken::new(),
        &runinator_platform::process_runner::NativeProcessRunner,
    )
    .unwrap();
    assert_eq!(
        result
            .output_json
            .as_ref()
            .and_then(|value| value.pointer("/response/result"))
            .and_then(Value::as_str),
        Some("permission denied")
    );
}

#[test]
fn steering_cancels_the_active_prompt_and_continues_the_session() {
    struct SteeringSink(
        std::sync::Mutex<
            Option<std::sync::mpsc::Receiver<runinator_models::runs::ProviderTerminalControl>>,
        >,
    );

    impl ProviderEventSink for SteeringSink {
        fn emit(&self, _event: ProviderExecutionEvent) {}

        fn take_terminal_control(
            &self,
        ) -> Option<std::sync::mpsc::Receiver<ProviderTerminalControl>> {
            self.0.lock().unwrap().take()
        }
    }

    let workspace = tempfile::tempdir().unwrap();
    fs::create_dir(workspace.path().join(".git")).unwrap();
    let binary = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/copilot_acp_steering.sh")
        .to_string_lossy()
        .into_owned();
    let request = request(
        Some(workspace.path().to_string_lossy().into_owned()),
        json!({
            "binary": binary,
            "prompt": "initial prompt",
            "harnessed": true,
            "allow_tools": ["read"],
        }),
    );
    let (sender, receiver) = std::sync::mpsc::channel();
    let sink = Arc::new(SteeringSink(std::sync::Mutex::new(Some(receiver))));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        sender
            .send(ProviderTerminalControl::Input {
                data: "steered prompt".into(),
            })
            .unwrap();
    });
    let result = run_copilot(
        &request,
        Some(sink),
        CancellationToken::new(),
        &runinator_platform::process_runner::NativeProcessRunner,
    )
    .unwrap();
    assert_eq!(
        result
            .output_json
            .as_ref()
            .and_then(|value| value.pointer("/response/result"))
            .and_then(Value::as_str),
        Some("steered response")
    );
}

#[test]
fn session_slot_persists_only_the_session_identifier() {
    let workspace = tempfile::tempdir().unwrap();
    fs::create_dir(workspace.path().join(".git")).unwrap();
    let request = request(
        Some(workspace.path().to_string_lossy().into_owned()),
        json!({ "prompt": "test", "session_slot": "reviewer" }),
    );
    let params: CopilotParams = serde_json::from_value(request.parameters.clone().into()).unwrap();
    let home = CopilotHome::prepare(&request, &params).unwrap();
    home.save_session(Some("session-1")).unwrap();
    assert_eq!(home.load_session().unwrap().as_deref(), Some("session-1"));
    let manifest = home.path.unwrap().join("runinator-session.json");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(manifest).unwrap()).unwrap(),
        json!({ "session_id": "session-1" })
    );
}

#[test]
fn stderr_budget_counts_bytes_and_preserves_unicode_boundaries() {
    let mut output = "a".repeat(MAX_STDERR_BYTES - 1);
    append_bounded(&mut output, "é");
    assert_eq!(output.len(), MAX_STDERR_BYTES);
    assert!(output.ends_with('\n'));
}

#[test]
fn reader_accepts_an_exact_budget_crlf_frame_and_drains_oversized_frames() {
    let input = format!(
        "{}\r\n{}\nok\n",
        "x".repeat(MAX_LINE_BYTES),
        "y".repeat(MAX_LINE_BYTES + 1)
    );
    let (sender, receiver) = std::sync::mpsc::sync_channel(3);
    let reader = spawn_reader(std::io::Cursor::new(input), "stdout", sender);
    let first = receiver.recv().unwrap();
    assert_eq!(first.content.len(), MAX_LINE_BYTES);
    assert!(!first.truncated);
    let oversized = receiver.recv().unwrap();
    assert_eq!(oversized.content.len(), MAX_LINE_BYTES);
    assert!(oversized.truncated);
    let next = receiver.recv().unwrap();
    assert_eq!(next.content, "ok");
    assert!(!next.truncated);
    reader.join().unwrap();
}
