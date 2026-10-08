//! Compact, bounded transport for immutable browsing cursors.
use runinator_models::errors::WORKSPACE_INVALID;
use runinator_platform::errors::SendableError;
pub(super) fn encode<T: serde::Serialize>(cursor: &T) -> Result<String, SendableError> {
    let json = serde_json::to_vec(cursor)?;
    if json.len() > 32768 {
        return Err(WORKSPACE_INVALID.error("cursor exceeds path budget"));
    }
    Ok(runinator_platform::encoding::base64_url_encode(
        zstd::bulk::compress(&json, 1)?,
    ))
}
pub(super) fn decode<T: serde::de::DeserializeOwned>(cursor: &str) -> Result<T, SendableError> {
    if cursor.len() > 16384 {
        return Err(WORKSPACE_INVALID.error("cursor too large"));
    }
    let bytes = runinator_platform::encoding::base64_url_decode(cursor)
        .map_err(|_| WORKSPACE_INVALID.error("invalid cursor"))?;
    let json = zstd::bulk::decompress(&bytes, 32768)
        .map_err(|_| WORKSPACE_INVALID.error("invalid cursor encoding"))?;
    serde_json::from_slice(&json).map_err(|_| WORKSPACE_INVALID.error("invalid cursor state"))
}
