use super::*;

#[test]
fn rejects_paths_that_escape_a_folder() {
    assert!(validate_relative_path("assets/logo.png").is_ok());
    assert!(validate_relative_path("../secret").is_err());
    assert!(validate_relative_path("/tmp/file").is_err());
}

#[test]
fn finds_file_descriptors_in_nested_values() {
    let descriptor = FileDescriptor {
        id: Uuid::nil(),
        name: "report.csv".into(),
        path: "reports/report.csv".into(),
        mime_type: "text/csv".into(),
        size_bytes: 2,
        sha256: "a".repeat(64),
    };
    let value = crate::json!({
        "attachments": [descriptor.to_value()],
        "metadata": { "keep": true },
    });

    assert_eq!(referenced_file_ids(&value), vec![Uuid::nil()]);
}
