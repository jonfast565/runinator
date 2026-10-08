use super::*;
use std::io::{BufReader, Cursor};

fn read(input: &[u8], limit: usize) -> Option<BoundedLine> {
    BoundedLine::read(&mut BufReader::with_capacity(2, input), limit).unwrap()
}

#[test]
fn terminators_do_not_consume_the_payload_budget() {
    for input in [b"abc\n".as_slice(), b"abc\r\n", b"abc", b"abc\r"] {
        assert_eq!(
            read(input, 3),
            Some(BoundedLine {
                bytes: b"abc".to_vec(),
                truncated: false
            })
        );
    }
}

#[test]
fn oversized_lines_are_drained_before_the_next_frame() {
    let mut reader = BufReader::with_capacity(2, Cursor::new(b"abcdef\r\nok\n"));
    assert_eq!(
        BoundedLine::read(&mut reader, 3).unwrap(),
        Some(BoundedLine {
            bytes: b"abc".to_vec(),
            truncated: true
        })
    );
    assert_eq!(
        BoundedLine::read(&mut reader, 3).unwrap(),
        Some(BoundedLine {
            bytes: b"ok".to_vec(),
            truncated: false
        })
    );
    assert_eq!(BoundedLine::read(&mut reader, 3).unwrap(), None);
}

#[test]
fn empty_and_zero_budget_lines_are_distinct_from_eof() {
    assert_eq!(read(b"", 0), None);
    for input in [b"\n".as_slice(), b"\r\n", b"\r"] {
        assert_eq!(
            read(input, 0),
            Some(BoundedLine {
                bytes: Vec::new(),
                truncated: false
            })
        );
    }
    for input in [b"x".as_slice(), b"x\n", b"x\r\n"] {
        assert_eq!(
            read(input, 0),
            Some(BoundedLine {
                bytes: Vec::new(),
                truncated: true
            })
        );
    }
}

#[test]
fn truncation_preserves_raw_bytes_for_the_callers_decoder() {
    assert_eq!(
        read("é\n".as_bytes(), 1),
        Some(BoundedLine {
            bytes: vec![0xc3],
            truncated: true
        })
    );
    assert_eq!(
        read(b"a\r\rb\n", 4),
        Some(BoundedLine {
            bytes: b"a\r\rb".to_vec(),
            truncated: false
        })
    );
}

#[test]
fn an_io_failure_is_propagated() {
    let mut reader = BufReader::new(failing_reader::FailingReader);
    assert_eq!(
        BoundedLine::read(&mut reader, 10).unwrap_err().to_string(),
        "reader failed"
    );
}

#[path = "bounded_line_tests/failing_reader.rs"]
mod failing_reader;
