use super::*;

#[test]
fn reader_accepts_an_exact_budget_crlf_frame_and_drains_oversized_frames() {
    let input = format!(
        "{}\r\n{}\nok\n",
        "x".repeat(MAX_LINE_BYTES),
        "y".repeat(MAX_LINE_BYTES + 1)
    );
    let (sender, receiver) = std::sync::mpsc::sync_channel(3);
    let reader = spawn_reader(std::io::Cursor::new(input), "stdout", sender);
    let first = receiver.recv().unwrap();
    assert_eq!(first.content.len(), MAX_LINE_BYTES);
    assert!(!first.truncated);
    let oversized = receiver.recv().unwrap();
    assert_eq!(oversized.content.len(), MAX_LINE_BYTES);
    assert!(oversized.truncated);
    let next = receiver.recv().unwrap();
    assert_eq!(next.content, "ok");
    assert!(!next.truncated);
    reader.join().unwrap();
}
