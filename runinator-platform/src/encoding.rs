//! Byte codecs with distinct strict and compatibility decoding contracts.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
pub fn base64_encode(bytes: impl AsRef<[u8]>) -> String {
    STANDARD.encode(bytes)
}
pub fn base64_decode(text: impl AsRef<[u8]>) -> Result<Vec<u8>, base64::DecodeError> {
    STANDARD.decode(text)
}
pub fn base64_url_encode(bytes: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}
pub fn base64_url_decode(text: impl AsRef<[u8]>) -> Result<Vec<u8>, base64::DecodeError> {
    URL_SAFE_NO_PAD.decode(text)
}

/// encodes RFC 3986 components, optionally retaining path separators.
pub fn percent_encode(value: &str, encode_slash: bool) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~')
            || (!encode_slash && byte == b'/')
        {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
/// rejects malformed escapes and invalid UTF-8; plus signs remain literal.
pub fn percent_decode(value: &str) -> Option<String> {
    String::from_utf8(decode_percent_bytes(value.as_bytes(), true)?).ok()
}
/// retains malformed escapes and replaces invalid UTF-8; plus signs remain literal.
pub fn percent_decode_lossy(value: &str) -> String {
    String::from_utf8_lossy(&decode_percent_bytes(value.as_bytes(), false).unwrap_or_default())
        .into_owned()
}
fn decode_percent_bytes(bytes: &[u8], strict: bool) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let byte = bytes
                .get(index + 1)
                .and_then(|byte| hex_value(*byte))
                .zip(bytes.get(index + 2).and_then(|byte| hex_value(*byte)));
            if let Some((hi, lo)) = byte {
                out.push((hi << 4) | lo);
                index += 3;
                continue;
            }
            if strict {
                return None;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    Some(out)
}

pub fn base64_decode_tolerant(text: &str) -> Result<Vec<u8>, String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let mut accumulator: u32 = 0;
    let mut bits = 0;
    for character in text.bytes() {
        if character == b'=' || character.is_ascii_whitespace() {
            continue;
        }
        let Some(value) = ALPHABET
            .iter()
            .position(|candidate| *candidate == character)
        else {
            return Err(format!("'{}' is not base64", character as char));
        };
        accumulator = (accumulator << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((accumulator >> bits) as u8);
        }
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "encoding_tests.rs"]
mod tests;

/// Preserves the diagnostic format used by callers of base64 0.22.
pub fn base64_error_legacy(error: &base64::DecodeError) -> String {
    match error {
        base64::DecodeError::InvalidLastSymbol { offset, symbol, .. } => {
            format!("Invalid last symbol {symbol}, offset {offset}.")
        }
        error => error.to_string(),
    }
}
