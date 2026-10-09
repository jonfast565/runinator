use super::*;
use crate::errors::{CLAUDE_PROCESS, CODEX_PROCESS, COPILOT_PROCESS};
use runinator_platform::errors::error_code_or_unknown;
#[test]
fn policies_preserve_provider_error_identity_and_timeout_details() {
    for policy in [&CLAUDE_PROCESS, &CODEX_PROCESS, &COPILOT_PROCESS] {
        let error = policy.map(ProcessFailure::Canceled, Duration::from_secs(7), "harness");
        assert_eq!(error_code_or_unknown(error.as_ref()), policy.canceled.code);
        let error = policy.map(ProcessFailure::TimedOut, Duration::from_secs(7), "harness");
        assert_eq!(error_code_or_unknown(error.as_ref()), policy.timeout.code);
        assert!(
            error
                .to_string()
                .contains(&format!("{} timed out after 7 seconds", policy.label))
        );
        let error = policy.map(
            ProcessFailure::Spawn(std::io::Error::other("missing")),
            Duration::from_secs(7),
            "harness",
        );
        assert_eq!(error_code_or_unknown(error.as_ref()), policy.spawn.code);
        assert!(
            error
                .to_string()
                .contains("failed to spawn harness: missing")
        );
        let error = policy.map(
            ProcessFailure::Io(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "closed",
            )),
            Duration::from_secs(7),
            "harness",
        );
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::BrokenPipe
        );
    }
}
