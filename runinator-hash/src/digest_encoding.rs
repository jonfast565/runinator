use base64::{Engine, engine::general_purpose::STANDARD};
pub fn sha256_hex_to_base64(value: &str) -> Option<String> {
    Some(STANDARD.encode(crate::parse_hex(value)?))
}
/// accepts hexadecimal or standard-base64 SHA-256 and returns lowercase hex.
pub fn sha256_from_checksum_header(value: &str) -> Option<String> {
    let value = value.trim();
    if crate::is_valid_hex(value) {
        return Some(value.to_ascii_lowercase());
    }
    let bytes = STANDARD.decode(value).ok()?;
    if bytes.len() != 32 {
        return None;
    }
    Some(hex::encode(bytes))
}
