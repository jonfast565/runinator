//! Bounded, draining reads for newline-delimited process and protocol streams.
use std::io::{self, BufRead};

#[derive(Debug, PartialEq, Eq)]
pub struct BoundedLine {
    /// Retained payload bytes, excluding LF and an optional trailing CR.
    pub bytes: Vec<u8>,
    pub truncated: bool,
}

impl BoundedLine {
    /// Retain at most `max_bytes` of payload while draining the entire line.
    /// Empty lines and a final unterminated line are returned; `None` means EOF before any bytes.
    pub fn read(reader: &mut impl BufRead, max_bytes: usize) -> io::Result<Option<Self>> {
        let mut bytes = Vec::with_capacity(max_bytes.min(8 * 1024));
        let mut seen = false;
        let mut payload_len = 0usize;
        let mut last_byte = None;
        loop {
            let available = reader.fill_buf()?;
            if available.is_empty() {
                if !seen {
                    return Ok(None);
                }
                break;
            }
            seen = true;
            let newline = available.iter().position(|byte| *byte == b'\n');
            let content_end = newline.unwrap_or(available.len());
            if content_end > 0 {
                last_byte = Some(available[content_end - 1]);
            }
            payload_len = payload_len.saturating_add(content_end);
            // One extra byte allows a trailing CR to be excluded from the payload budget.
            let retained = max_bytes
                .saturating_add(1)
                .saturating_sub(bytes.len())
                .min(content_end);
            bytes.extend_from_slice(&available[..retained]);
            reader.consume(newline.map_or(content_end, |index| index + 1));
            if newline.is_some() {
                break;
            }
        }
        if last_byte == Some(b'\r') {
            payload_len = payload_len.saturating_sub(1);
            bytes.truncate(payload_len);
        }
        let truncated = payload_len > max_bytes;
        bytes.truncate(max_bytes);
        Ok(Some(Self { bytes, truncated }))
    }
}

#[cfg(test)]
#[path = "bounded_line_tests.rs"]
mod tests;
