use super::*;
use std::os::unix::process::ExitStatusExt;

fn output(code: i32, stdout: &[u8], stderr: &[u8]) -> std::process::Output {
    std::process::Output {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.to_vec(),
        stderr: stderr.to_vec(),
    }
}

#[test]
fn cli_output_limit_precedes_failure_classification() {
    let error = decode_cli_output(output(1, b"123", b"rate limit"), 12).unwrap_err();
    assert_eq!(error.descriptor(), crate::errors::COMMAND_FAILED);
    assert_eq!(error.detail(), "response exceeds 12 bytes");
    let error = decode_cli_output(output(1, b"123", b"rate limit"), 13).unwrap_err();
    assert_eq!(error.descriptor(), crate::errors::HTTP_ERROR);
    assert!(error.is_rate_limited());
}

#[test]
fn cli_failure_trims_stderr_and_preserves_error_contract() {
    let error = decode_cli_output(output(1, b"", b"  failed\n"), 100).unwrap_err();
    assert_eq!(error.descriptor(), crate::errors::COMMAND_FAILED);
    assert_eq!(error.detail(), "failed");
}

#[test]
fn response_decoding_preserves_empty_status_and_json_errors() {
    assert_eq!(decode(204, " \n").unwrap(), json!({"status": 204}));
    assert_eq!(
        decode_cli_output(output(0, b"", b""), 0).unwrap(),
        json!({"status": 200})
    );
    assert_eq!(decode(200, "[1]").unwrap(), json!([1]));
    assert_eq!(
        decode(200, "invalid").unwrap_err().descriptor(),
        crate::errors::INVALID_JSON
    );
}

#[tokio::test]
async fn command_wait_preserves_io_and_timeout_errors() {
    let error = command_output(Duration::from_secs(1), async {
        Err(std::io::Error::other("wait failed"))
    })
    .await
    .unwrap_err();
    assert_eq!(error.descriptor(), crate::errors::COMMAND_FAILED);
    assert_eq!(error.detail(), "wait failed");
    let error = command_output(Duration::ZERO, std::future::pending())
        .await
        .unwrap_err();
    assert_eq!(error.descriptor(), crate::errors::COMMAND_FAILED);
    assert_eq!(error.detail(), "request timed out");
}
