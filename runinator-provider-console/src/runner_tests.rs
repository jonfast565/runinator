use super::working_dir;
use runinator_platform::cancellation_token::CancellationToken;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc::Receiver},
    time::{Duration, Instant},
};

use runinator_models::{
    runs::{ProviderExecutionEvent, ProviderExecutionRequest, ProviderTerminalControl},
    value::Value,
};
use runinator_plugin::provider::ProviderEventSink;

#[cfg(unix)]
#[test]
fn interactive_commands_receive_input_and_stream_terminal_bytes() {
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "console".into(),
        action_function: "run".into(),
        parameters: Value::Null,
        timeout_secs: 5,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let (sender, receiver) = std::sync::mpsc::channel();
    let sink = Arc::new(TerminalSink {
        events: Mutex::new(Vec::new()),
        controls: Mutex::new(Some(receiver)),
    });
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        sender
            .send(ProviderTerminalControl::Resize {
                cols: 100,
                rows: 30,
            })
            .unwrap();
        sender
            .send(ProviderTerminalControl::Input {
                data: "hello\r".into(),
            })
            .unwrap();
    });

    super::execute_interactive(
        &request,
        Some(sink.clone() as Arc<dyn ProviderEventSink>),
        CancellationToken::new(),
        "read value; printf 'got:%s\\n' \"$value\"".into(),
        Duration::from_secs(5),
        Instant::now(),
    )
    .unwrap();

    let terminal = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            ProviderExecutionEvent::Chunk { stream, content } if stream == "terminal" => {
                Some(content.as_str())
            }
            _ => None,
        })
        .collect::<String>();
    assert!(terminal.contains("got:hello"), "{terminal:?}");
}

#[test]
fn input_action_waits_for_a_line_and_emits_the_prompt_lifecycle() {
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "console".into(),
        action_function: "input".into(),
        parameters: Value::from(serde_json::json!({ "prompt": "Your name?" })),
        timeout_secs: 5,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let (sender, receiver) = std::sync::mpsc::channel();
    sender
        .send(ProviderTerminalControl::Resize { cols: 80, rows: 24 })
        .unwrap();
    sender
        .send(ProviderTerminalControl::Input {
            data: "Ada\r".into(),
        })
        .unwrap();
    let sink = Arc::new(TerminalSink {
        events: Mutex::new(Vec::new()),
        controls: Mutex::new(Some(receiver)),
    });

    let result = super::execute_input_with_permission(
        &request,
        Some(sink.clone() as Arc<dyn ProviderEventSink>),
        CancellationToken::new(),
        true,
    )
    .unwrap();

    assert_eq!(
        result.output_json,
        Some(Value::from(serde_json::json!({ "value": "Ada" })))
    );
    let events = sink.events.lock().unwrap();
    let interactions = events
        .iter()
        .filter_map(|event| match event {
            ProviderExecutionEvent::TerminalInteraction { interaction } => Some(interaction),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(interactions.len(), 2);
    assert_eq!(interactions[0].sequence, 1);
    assert_eq!(
        interactions[0].state,
        runinator_models::runs::TerminalInteractionState::InputRequired
    );
    assert_eq!(interactions[0].prompt.as_deref(), Some("Your name?"));
    assert_eq!(interactions[1].sequence, 2);
    assert_eq!(
        interactions[1].state,
        runinator_models::runs::TerminalInteractionState::InputAccepted
    );
}

#[test]
fn working_dir_reads_env_path() {
    // a non-empty, trimmed path is used; unset/empty/blank inherit the process cwd (None).
    assert_eq!(
        working_dir(Some("/tmp/work")),
        Some(PathBuf::from("/tmp/work"))
    );
    assert_eq!(
        working_dir(Some("  /tmp/work  ")),
        Some(PathBuf::from("/tmp/work"))
    );
    assert_eq!(working_dir(Some("")), None);
    assert_eq!(working_dir(Some("   ")), None);
    assert_eq!(working_dir(None), None);
}

#[cfg(unix)]
#[test]
fn noninteractive_commands_stream_stdout_and_stderr() {
    let request = ProviderExecutionRequest {
        run_id: None,
        action_name: "console".into(),
        action_function: "run".into(),
        parameters: Value::from(serde_json::json!({
            "command": "printf 'ordinary\\n'; printf 'warning\\n' >&2"
        })),
        timeout_secs: 5,
        artifact_dir: String::new(),
        events_jsonl_path: String::new(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let sink = Arc::new(RecordingSink::default());

    super::execute_command(
        &request,
        Some(sink.clone() as Arc<dyn ProviderEventSink>),
        CancellationToken::new(),
    )
    .unwrap();

    let events = sink.0.lock().unwrap();
    assert!(events.iter().any(|event| matches!(
        event,
        ProviderExecutionEvent::Chunk { stream, content }
            if stream == "stdout" && content == "ordinary"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        ProviderExecutionEvent::Chunk { stream, content }
            if stream == "stderr" && content == "warning"
    )));
}

#[path = "runner_tests/terminal_sink.rs"]
mod terminal_sink;
use terminal_sink::TerminalSink;

#[path = "runner_tests/recording_sink.rs"]
mod recording_sink;
use recording_sink::RecordingSink;

#[test]
fn input_line_preserves_split_escape_sequences_and_unicode_editing() {
    let (sender, receiver) = std::sync::mpsc::channel();
    for data in ["Aé", "\u{1b}[", "D\u{7f}da", "\rignored"] {
        sender
            .send(ProviderTerminalControl::Input { data: data.into() })
            .unwrap();
    }
    let sink = RecordingSink::default();
    let value = super::read_terminal_line(
        &receiver,
        &sink,
        &CancellationToken::new(),
        Duration::from_secs(1),
    )
    .unwrap();
    assert_eq!(value, "Ada");
    let events = sink.0.lock().unwrap();
    let echo = events
        .iter()
        .map(|event| match event {
            ProviderExecutionEvent::Chunk { stream, content } => {
                assert_eq!(stream, "terminal");
                assert!(!content.is_empty());
                content.as_str()
            }
            _ => panic!("unexpected input event"),
        })
        .collect::<Vec<_>>();
    assert_eq!(echo, ["Aé", "\u{8} \u{8}da"]);
}

#[test]
fn input_eot_returns_without_echoing_the_pending_chunk() {
    let (sender, receiver) = std::sync::mpsc::channel();
    sender
        .send(ProviderTerminalControl::Input {
            data: "Ada\u{4}".into(),
        })
        .unwrap();
    let sink = RecordingSink::default();
    let value = super::read_terminal_line(
        &receiver,
        &sink,
        &CancellationToken::new(),
        Duration::from_secs(1),
    )
    .unwrap();
    assert_eq!(value, "Ada");
    assert!(sink.0.lock().unwrap().is_empty());
}
