use super::*;
#[test]
fn byte_limits_preserve_ascii_and_never_split_unicode() {
    assert_eq!(sanitize_file_stem(&"a".repeat(121)), "a".repeat(120));
    let input = format!("{}é", "a".repeat(119));
    assert_eq!(sanitize_file_stem(&input), "a".repeat(119));
    let mut text = "🙂abc".to_string();
    truncate_bytes(&mut text, 3);
    assert_eq!(text, "");
    assert_eq!(truncate("é🙂abcd", 5), "é🙂...");
    assert_eq!(sanitize_file_stem(" ..a/b:*.. "), "a_b__");
}

#[test]
fn borrowed_prefixes_and_bounded_appends_use_the_same_unicode_boundary() {
    assert_eq!(prefix_bytes("abé", 3), "ab");
    let mut output = "ab".to_string();
    append_bounded(&mut output, "éz", 3);
    assert_eq!(output, "ab");
    append_bounded(&mut output, "éz", 5);
    assert_eq!(output, "abéz");
}
