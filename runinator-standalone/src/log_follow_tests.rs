use super::*;

#[test]
fn log_follow_continues_appends_and_restarts_after_rotation_or_truncation() {
    assert_eq!(
        log_follow_start("one\ntwo\n", "one\ntwo\nthree\n", 2, 3, 10),
        2
    );
    assert_eq!(log_follow_start("one\ntwo\n", "replacement\n", 2, 1, 10), 0);
    assert_eq!(log_follow_start("one\ntwo\n", "", 2, 0, 10), 0);
    assert_eq!(log_follow_start("", "one\ntwo\nthree\n", 0, 3, 2), 1);
}
