//! JSON-RPC envelopes and flushed line framing.
use super::*;
use crate::errors::{CODEX_PROTOCOL, COPILOT_PROTOCOL};
#[path = "json_rpc_writer_tests/write_probe.rs"]
mod write_probe;
use write_probe::WriteProbe;

#[test]
fn requests_notifications_and_responses_are_individually_framed() {
    let mut output = WriteProbe::default();
    let mut writer = JsonRpcWriter::new(&mut output, COPILOT_PROTOCOL, None);
    writer
        .request(7, "session/prompt", json!({ "text": "hello\n世界" }))
        .unwrap();
    writer.notification("initialized", Value::Null).unwrap();
    writer
        .value(json!({ "jsonrpc": "2.0", "id": "server-id", "result": {} }))
        .unwrap();
    let text = String::from_utf8(output.bytes.clone()).unwrap();
    let frames: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(frames.len(), 3);
    assert_eq!(
        frames[0],
        json!({ "jsonrpc": "2.0", "id": 7, "method": "session/prompt", "params": { "text": "hello\n世界" } })
    );
    assert_eq!(
        frames[1],
        json!({ "jsonrpc": "2.0", "method": "initialized", "params": null })
    );
    assert_eq!(frames[2]["id"], "server-id");
    assert!(text.ends_with('\n'));
    assert_eq!(output.flushes, 3);
}

#[test]
fn separator_and_flush_failures_keep_provider_write_context() {
    for fail_separator in [false, true] {
        let mut output = WriteProbe {
            fail_separator,
            fail_flush: !fail_separator,
            ..Default::default()
        };
        let error = JsonRpcWriter::new(
            &mut output,
            CODEX_PROTOCOL,
            Some("could not write Codex request"),
        )
        .notification("initialized", Value::Null)
        .unwrap_err();
        assert!(error.to_string().contains(CODEX_PROTOCOL.code));
        assert!(error.to_string().contains("could not write Codex request"));
    }
    let mut output = WriteProbe {
        fail_flush: true,
        ..Default::default()
    };
    let error = JsonRpcWriter::new(&mut output, COPILOT_PROTOCOL, None)
        .notification("initialized", Value::Null)
        .unwrap_err();
    assert!(error.to_string().contains(COPILOT_PROTOCOL.code));
    assert!(error.to_string().contains("flush refused"));
}

#[test]
fn payload_serialization_failure_does_not_gain_separator_context() {
    let mut output = WriteProbe {
        fail_payload: true,
        ..Default::default()
    };
    let error = JsonRpcWriter::new(
        &mut output,
        CODEX_PROTOCOL,
        Some("could not write Codex request"),
    )
    .notification("initialized", Value::Null)
    .unwrap_err();
    assert!(error.to_string().contains("payload refused"));
    assert!(!error.to_string().contains("could not write Codex request"));
}
