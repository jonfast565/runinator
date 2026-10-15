use super::*;

#[test]
fn queued_controls_are_bounded_and_appends_are_delivered_once() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("controls");
    let first = vec![b'a'; 1024 * 1024 + 10];
    fs::write(&path, &first).unwrap();
    let chunk = read_controls(&path, 0).unwrap();
    assert_eq!(chunk.len(), 1024 * 1024);
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"new")
        .unwrap();
    let next = read_controls(&path, chunk.len() as u64).unwrap();
    assert_eq!(next, [vec![b'a'; 10], b"new".to_vec()].concat());
    assert!(
        read_controls(&path, (chunk.len() + next.len()) as u64)
            .unwrap()
            .is_empty()
    );
    fs::write(&path, b"truncated").unwrap();
    assert!(read_controls(&path, chunk.len() as u64).is_err());
}
