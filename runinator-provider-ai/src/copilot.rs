use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use runinator_models::{
    errors::SendableError,
    json,
    runs::{
        ProviderExecutionEvent, ProviderExecutionRequest, ProviderTerminalControl,
        TaskExecutionResult,
    },
    value::Value,
};
use runinator_plugin::{cancel::CancellationToken, provider::ProviderEventSink};
use runinator_provider_support::process_runner::{ProcessFailure, ProcessRequest, ProcessRunner};

use crate::{
    errors::{
        COPILOT_CANCELED, COPILOT_EXIT_CODE, COPILOT_INPUT, COPILOT_PROTOCOL, COPILOT_SPAWN,
        COPILOT_TIMEOUT,
    },
    params::{CopilotParams, parse_params},
    usage::{copilot_usage, emit as emit_usage},
};

const MAX_LINE_BYTES: usize = 1024 * 1024;
const MAX_EVENT_BYTES: usize = 16 * 1024 * 1024;
const MAX_EVENTS: usize = 10_000;
const MAX_STDERR_BYTES: usize = 64 * 1024;

pub(crate) fn run_copilot(
    request: &ProviderExecutionRequest,
    sink: Option<Arc<dyn ProviderEventSink>>,
    token: CancellationToken,
    runner: &dyn ProcessRunner,
) -> Result<TaskExecutionResult, SendableError> {
    let params: CopilotParams = parse_params(request)?;
    validate_params(&params, request)?;
    if token.is_cancelled() {
        return Err(COPILOT_CANCELED.bare());
    }
    if params.harnessed {
        run_acp(request, params, sink, token)
    } else {
        run_once(request, &params, sink, token, runner)
    }
}

fn validate_params(
    params: &CopilotParams,
    request: &ProviderExecutionRequest,
) -> Result<(), SendableError> {
    if params.resume_session.is_some() && params.session_slot.is_some() {
        return Err(COPILOT_INPUT.error("resume_session and session_slot are mutually exclusive"));
    }
    if params.session_slot.is_some() && request.workspace_path.is_none() {
        return Err(COPILOT_INPUT.error("session_slot requires a portable workspace"));
    }
    if params.harnessed && params.allow_tools.is_empty() {
        return Err(COPILOT_INPUT.error("harnessed mode requires at least one allow_tools rule"));
    }
    if params.mission_mcp
        && params
            .mission_id
            .as_deref()
            .and_then(|value| value.parse::<uuid::Uuid>().ok())
            .is_none()
    {
        return Err(COPILOT_INPUT.error("mission_mcp requires a valid mission_id UUID"));
    }
    if let Some(slot) = params.session_slot.as_deref()
        && (slot.is_empty()
            || slot.len() > 64
            || !slot
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    {
        return Err(
            COPILOT_INPUT.error("session_slot must be 1-64 ASCII letters, digits, '-' or '_'")
        );
    }
    for value in params
        .allow_tools
        .iter()
        .chain(&params.allow_urls)
        .chain(&params.available_tools)
    {
        if value.trim().is_empty() || value.contains('\0') {
            return Err(COPILOT_INPUT.error("permission and tool entries must be non-blank"));
        }
    }
    Ok(())
}

fn run_once(
    request: &ProviderExecutionRequest,
    params: &CopilotParams,
    sink: Option<Arc<dyn ProviderEventSink>>,
    token: CancellationToken,
    runner: &dyn ProcessRunner,
) -> Result<TaskExecutionResult, SendableError> {
    let home = CopilotHome::prepare(request, params)?;
    let mut command = Command::new(&params.binary);
    command.args(common_args(params, false));
    command.args(["--output-format", "json", "--stream", "on"]);
    if let Some(session) = resolved_session(params, &home)? {
        command.arg(format!("--resume={session}"));
    }
    if params.mission_mcp {
        command.arg(format!(
            "--additional-mcp-config={}",
            mission_mcp_config(params)
        ));
    }
    command.args(["--prompt", &params.prompt]);
    configure_command(&mut command, request, params.working_dir.as_deref(), &home)?;
    let timeout = Duration::from_secs(request.timeout_secs.max(1) as u64);
    let result = runner
        .run(ProcessRequest {
            command: &mut command,
            input: None,
            timeout,
            cancellation: &token,
            sink: sink.clone(),
        })
        .map_err(|error| map_process_error(error, timeout, &params.binary))?;
    let parsed = parse_jsonl(&result.output.stdout, sink.as_ref())?;
    emit_usage(
        sink.as_ref(),
        copilot_usage(&parsed.usage, params.model.as_deref()),
    );
    if !result.status.success() {
        return Err(COPILOT_EXIT_CODE.error(format!(
            "copilot exited with {}: {}",
            result.status, result.output.stderr
        )));
    }
    home.save_session(parsed.session_id.as_deref())?;
    Ok(result_value(
        params,
        parsed.result,
        parsed.session_id,
        parsed.usage,
        None,
    ))
}

fn run_acp(
    request: &ProviderExecutionRequest,
    params: CopilotParams,
    sink: Option<Arc<dyn ProviderEventSink>>,
    token: CancellationToken,
) -> Result<TaskExecutionResult, SendableError> {
    let home = CopilotHome::prepare(request, &params)?;
    let working_dir = runinator_provider_support::resolve_working_dir(
        request.workspace_path.as_deref(),
        params.working_dir.as_deref(),
    )?;
    let cwd = working_dir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .map_err(|error| COPILOT_INPUT.error(error))?;
    let mut command = Command::new(&params.binary);
    command
        .args(common_args(&params, true))
        .args(["--acp", "--stdio"]);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_command(&mut command, request, params.working_dir.as_deref(), &home)?;
    let mut child = ChildGuard(command.spawn().map_err(|error| {
        COPILOT_SPAWN.error(format!("failed to spawn {}: {error}", params.binary))
    })?);
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| COPILOT_SPAWN.error("Copilot ACP stdin unavailable"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| COPILOT_SPAWN.error("Copilot ACP stdout unavailable"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| COPILOT_SPAWN.error("Copilot ACP stderr unavailable"))?;
    let (sender, receiver) = mpsc::sync_channel(128);
    let _stdout_reader = spawn_reader(stdout, "stdout", sender.clone());
    let _stderr_reader = spawn_reader(stderr, "stderr", sender);
    let mut session = AcpSession::new(sink.clone(), request.timeout_secs, token);

    send_request(
        &mut stdin,
        1,
        "initialize",
        json!({
            "protocolVersion": 1,
            "clientInfo": { "name": "runinator", "title": "Runinator", "version": env!("CARGO_PKG_VERSION") },
            "clientCapabilities": {},
        }),
    )?;
    let initialized = session.wait_response(&mut child, &mut stdin, &receiver, 1)?;
    if initialized
        .pointer("/result/protocolVersion")
        .and_then(Value::as_i64)
        != Some(1)
    {
        return Err(COPILOT_PROTOCOL.error("Copilot ACP did not negotiate protocol version 1"));
    }

    let requested_session = resolved_session(&params, &home)?;
    let mcp_servers = if params.mission_mcp {
        vec![json!({
            "name": "runinator-mission",
            "command": "runinatorctl",
            "args": ["mcp", "--mission-only", "--mission-id", params.mission_id],
            "env": [],
        })]
    } else {
        Vec::new()
    };
    let cwd_text = cwd.to_string_lossy().into_owned();
    let (method, values) = match requested_session.as_deref() {
        Some(session_id) => (
            "session/load",
            json!({ "sessionId": session_id, "cwd": cwd_text, "mcpServers": mcp_servers }),
        ),
        None => (
            "session/new",
            json!({ "cwd": cwd_text, "mcpServers": mcp_servers }),
        ),
    };
    send_request(&mut stdin, 2, method, values)?;
    let opened = session.wait_response(&mut child, &mut stdin, &receiver, 2)?;
    let session_id = opened
        .pointer("/result/sessionId")
        .and_then(Value::as_str)
        .or(requested_session.as_deref())
        .ok_or_else(|| COPILOT_PROTOCOL.error("Copilot ACP did not return a session id"))?
        .to_owned();
    home.save_session(Some(&session_id))?;
    let completed = session.run_prompt(
        &mut child,
        &mut stdin,
        &receiver,
        &session_id,
        &params.prompt,
    )?;
    emit_usage(
        sink.as_ref(),
        copilot_usage(&completed.usage, params.model.as_deref()),
    );
    let _ = child.kill();
    let _ = child.wait();
    Ok(result_value(
        &params,
        completed.result,
        Some(session_id),
        completed.usage,
        Some(completed.stop_reason),
    ))
}

fn common_args(params: &CopilotParams, acp: bool) -> Vec<String> {
    let mut args = vec![
        "--no-ask-user".into(),
        "--no-auto-update".into(),
        "--no-color".into(),
        "--no-remote".into(),
        "--secret-env-vars=COPILOT_GITHUB_TOKEN,GH_TOKEN,GITHUB_TOKEN".into(),
    ];
    if let Some(model) = params
        .model
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        args.extend(["--model".into(), model.into()]);
    }
    if let Some(effort) = params
        .reasoning_effort
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        args.extend(["--effort".into(), effort.into()]);
    }
    for rule in &params.allow_tools {
        args.push(format!("--allow-tool={rule}"));
    }
    for rule in &params.allow_urls {
        args.push(if acp {
            format!("--allow-tool=url({rule})")
        } else {
            format!("--allow-url={rule}")
        });
    }
    if params.mission_mcp {
        args.push("--allow-tool=runinator-mission".into());
    }
    if !params.available_tools.is_empty() {
        args.push(format!(
            "--available-tools={}",
            params.available_tools.join(",")
        ));
    }
    args
}

fn configure_command(
    command: &mut Command,
    request: &ProviderExecutionRequest,
    working_dir: Option<&str>,
    home: &CopilotHome,
) -> Result<(), SendableError> {
    if let Some(dir) = runinator_provider_support::resolve_working_dir(
        request.workspace_path.as_deref(),
        working_dir,
    )? {
        command.current_dir(dir);
    }
    command.env("COPILOT_AUTO_UPDATE", "false");
    if let Some(profile) = &request.execution_profile {
        if let Some(profile_home) = &profile.home {
            command.env("HOME", profile_home);
        }
        command.envs(&profile.environment);
    }
    if let Some(path) = home.path.as_deref() {
        command.env("COPILOT_HOME", path);
    }
    runinator_provider_support::apply_command_credentials(command, request);
    Ok(())
}

fn mission_mcp_config(params: &CopilotParams) -> String {
    json!({
        "mcpServers": {
            "runinator-mission": {
                "command": "runinatorctl",
                "args": ["mcp", "--mission-only", "--mission-id", params.mission_id],
            }
        }
    })
    .to_string()
}

fn result_value(
    params: &CopilotParams,
    result: String,
    session_id: Option<String>,
    usage: Value,
    stop_reason: Option<String>,
) -> TaskExecutionResult {
    TaskExecutionResult {
        message: Some(match params.role.as_deref() {
            Some(role) => format!("GitHub Copilot {role} session completed"),
            None => "GitHub Copilot completed".into(),
        }),
        output_json: Some(json!({
            "response": { "result": result },
            "harness": {
                "role": params.role,
                "session_id": session_id,
                "stop_reason": stop_reason,
                "usage": usage,
            }
        })),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    }
}

fn parse_jsonl(
    output: &str,
    sink: Option<&Arc<dyn ProviderEventSink>>,
) -> Result<ExecResult, SendableError> {
    let mut result = None;
    let mut session_id = None;
    let mut usage = Value::Null;
    let mut bytes = 0usize;
    for (index, line) in output.lines().enumerate() {
        if index >= MAX_EVENTS || line.len() > MAX_LINE_BYTES {
            return Err(COPILOT_PROTOCOL.error("Copilot JSONL exceeded its bounded event limits"));
        }
        bytes = bytes.saturating_add(line.len());
        if bytes > MAX_EVENT_BYTES {
            return Err(COPILOT_PROTOCOL.error("Copilot JSONL exceeded its bounded byte limit"));
        }
        let event: Value = serde_json::from_str(line)
            .map_err(|error| COPILOT_PROTOCOL.error(format!("invalid Copilot JSONL: {error}")))?;
        let kind = event.get("type").and_then(Value::as_str).unwrap_or("event");
        if let Some(sink) = sink {
            sink.emit(ProviderExecutionEvent::Progress {
                kind: format!("copilot.{kind}"),
                payload: event.clone(),
            });
        }
        match kind {
            "assistant.message" => {
                result = event
                    .pointer("/data/content")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            }
            "result" => {
                session_id = event
                    .get("sessionId")
                    .or_else(|| event.pointer("/data/sessionId"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                usage = event
                    .get("usage")
                    .or_else(|| event.pointer("/data/usage"))
                    .cloned()
                    .unwrap_or(Value::Null);
            }
            _ => {}
        }
    }
    Ok(ExecResult {
        result: result.ok_or_else(|| {
            COPILOT_PROTOCOL.error("Copilot completed without an assistant message")
        })?,
        session_id,
        usage,
    })
}

fn send_request(
    stdin: &mut ChildStdin,
    id: i64,
    method: &str,
    params: Value,
) -> Result<(), SendableError> {
    send_value(
        stdin,
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
    )
}

fn send_notification(
    stdin: &mut ChildStdin,
    method: &str,
    params: Value,
) -> Result<(), SendableError> {
    send_value(
        stdin,
        json!({ "jsonrpc": "2.0", "method": method, "params": params }),
    )
}

fn send_value(stdin: &mut ChildStdin, value: Value) -> Result<(), SendableError> {
    serde_json::to_writer(&mut *stdin, &value).map_err(|error| COPILOT_PROTOCOL.error(error))?;
    stdin
        .write_all(b"\n")
        .and_then(|_| stdin.flush())
        .map_err(|error| COPILOT_PROTOCOL.error(error))
}

fn spawn_reader(
    stream: impl Read + Send + 'static,
    name: &'static str,
    sender: mpsc::SyncSender<Line>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        while let Ok(Some((buffer, truncated))) = read_bounded_line(&mut reader) {
            let content = String::from_utf8_lossy(&buffer)
                .trim_end_matches(['\r', '\n'])
                .to_owned();
            if sender
                .send(Line {
                    stream: name.into(),
                    content,
                    truncated,
                })
                .is_err()
            {
                break;
            }
        }
    })
}

fn read_bounded_line(reader: &mut impl BufRead) -> std::io::Result<Option<(Vec<u8>, bool)>> {
    let mut buffer = Vec::new();
    let mut truncated = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return if buffer.is_empty() {
                Ok(None)
            } else {
                Ok(Some((buffer, truncated)))
            };
        }
        let line_end = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |index| index + 1);
        let remaining = MAX_LINE_BYTES.saturating_sub(buffer.len());
        let copied = remaining.min(line_end);
        let complete = available[..line_end].ends_with(b"\n");
        buffer.extend_from_slice(&available[..copied]);
        truncated |= copied < line_end;
        reader.consume(line_end);
        if complete {
            return Ok(Some((buffer, truncated)));
        }
    }
}

fn append_bounded(output: &mut String, line: &str) {
    let remaining = MAX_STDERR_BYTES.saturating_sub(output.len());
    output.extend(line.chars().take(remaining));
    if output.len() < MAX_STDERR_BYTES {
        output.push('\n');
    }
}

fn map_process_error(error: ProcessFailure, timeout: Duration, binary: &str) -> SendableError {
    match error {
        ProcessFailure::Canceled => COPILOT_CANCELED.bare(),
        ProcessFailure::TimedOut => COPILOT_TIMEOUT.error(format!(
            "GitHub Copilot timed out after {} seconds",
            timeout.as_secs()
        )),
        ProcessFailure::Spawn(error) => {
            COPILOT_SPAWN.error(format!("failed to spawn {binary}: {error}"))
        }
        ProcessFailure::Io(error) => Box::new(error),
    }
}

#[cfg(test)]
#[path = "copilot_tests.rs"]
mod tests;

mod acp_session;
use acp_session::AcpSession;
mod child_guard;
use child_guard::ChildGuard;
mod completed_prompt;
use completed_prompt::CompletedPrompt;
mod copilot_home;
use copilot_home::{CopilotHome, resolved_session};
mod exec_result;
use exec_result::ExecResult;
mod line;
use line::Line;
