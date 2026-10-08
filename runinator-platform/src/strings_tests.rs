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
