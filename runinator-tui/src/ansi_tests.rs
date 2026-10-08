use super::*;

#[test]
fn preserves_sgr_colors_and_plain_search_text() {
    let mut parser = AnsiParser::default();
    let line = parser.parse_line("\u{1b}[1;31mfailed\u{1b}[0m\t now");
    assert_eq!(line.plain, "failed  now");
    assert_eq!(line.spans[0].style.fg, Some(Color::Red));
    assert!(line.spans[0].style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn strips_cursor_and_osc_controls() {
    let mut parser = AnsiParser::default();
    let line = parser.parse_line("a\u{1b}[2Kb\u{1b}]0;secret\u{7}c");
    assert_eq!(line.plain, "abc");
}

#[test]
fn style_carries_across_physical_lines() {
    let mut parser = AnsiParser::default();
    parser.parse_line("\u{1b}[32mfirst");
    let second = parser.parse_line("second\u{1b}[0m");
    assert_eq!(second.spans[0].style.fg, Some(Color::Green));
}

#[test]
fn fragmented_escape_is_completed_by_the_next_chunk() {
    let mut parser = AnsiParser::default();
    let first = parser.parse_line("before\u{1b}[3");
    assert_eq!(first.plain, "before");
    let second = parser.parse_line("1mred\u{1b}[0m");
    assert_eq!(second.plain, "red");
    assert_eq!(second.spans[0].style.fg, Some(Color::Red));
}
