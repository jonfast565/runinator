use super::*;

#[test]
fn sheet_names_replace_forbidden_and_control_characters() {
    assert_eq!(sanitize_sheet_name("a:\\/?*[]\n\tb"), "a_________b");
}

#[test]
fn sheet_names_trim_spaces_then_apostrophes() {
    assert_eq!(sanitize_sheet_name("  'report'  "), "report");
    assert_eq!(sanitize_sheet_name("' report '"), " report ");
}

#[test]
fn empty_sheet_names_use_the_default() {
    for name in ["", "   ", "''", "  ''  "] {
        assert_eq!(sanitize_sheet_name(name), "Sheet1");
    }
}

#[test]
fn sheet_names_retain_the_existing_byte_limit() {
    assert_eq!(sanitize_sheet_name(&"a".repeat(32)), "a".repeat(31));
    assert_eq!(sanitize_sheet_name(&"é".repeat(15)), "é".repeat(15));
}

#[test]
fn row_writes_preserve_worksheet_errors() {
    let mut worksheet = Worksheet::new();
    let err = write_row(&mut worksheet, 1_048_576, &["value".to_string()]).unwrap_err();
    assert!(matches!(err, XlsxError::RowColumnLimitError));
    assert!(write_row(&mut worksheet, 1_048_576, &[]).is_ok());
}

#[test]
fn sheet_names_keep_the_byte_budget_without_splitting_utf8() {
    assert_eq!(
        sanitize_sheet_name(&format!("{}é", "a".repeat(30))),
        "a".repeat(30)
    );
    assert_eq!(sanitize_sheet_name("/:?*[]"), "______");
}
