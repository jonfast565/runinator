use super::*;

#[test]
fn cancellation_and_deadline_win_over_diagnostics_after_cleanup() {
    let failed = || INVOCATION_FAILED.error("preparation process failed");
    let token = CancellationToken::new();
    let code = |error: SendableError| {
        runinator_platform::errors::error_code_or_unknown(error.as_ref()).to_owned()
    };
    assert_eq!(
        code(execution_error(failed(), Instant::now(), &token)),
        "FUNC005"
    );
    assert_eq!(
        code(execution_error(
            failed(),
            Instant::now() + std::time::Duration::from_secs(10),
            &token
        )),
        "FUNC004"
    );
    token.cancel();
    assert_eq!(
        code(execution_error(failed(), Instant::now(), &token)),
        "FUNC006"
    );
}
