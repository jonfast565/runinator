use super::*;
#[test]
fn descriptors_preserve_code_message_and_downcast_identity() {
    let descriptor = ErrorDescriptor::new("TEST001", "test.failure", "Failure");
    let error = descriptor.error("detail");
    assert_eq!(error.to_string(), "test.failure: TEST001 - Failure: detail");
    assert_eq!(
        extract_error_code(error.as_ref()).as_deref(),
        Some("TEST001")
    );
    assert_eq!(
        error
            .downcast_ref::<RuntimeError>()
            .unwrap()
            .numbered_code(),
        Some("TEST001")
    );
    assert_eq!(
        descriptor.bare().to_string(),
        "test.failure: TEST001 - Failure"
    );
    let boxed = to_sendable(std::io::Error::other("BLOB005 - example"));
    assert!(boxed.downcast_ref::<std::io::Error>().is_some());
    assert_eq!(
        extract_error_code(boxed.as_ref()).as_deref(),
        Some("BLOB005")
    );
    assert_eq!(
        error_code_or_unknown(&std::io::Error::other("ordinary error")),
        "UNKNOWN"
    );
}
#[test]
fn runtime_errors_are_send_and_sync_without_unsafe_implementations() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<RuntimeError>();
}
