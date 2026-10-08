/// Verify a bearer credential without leaking a length-dependent early mismatch.
pub fn verify_bearer(expected: &str, authorization: &str) -> bool {
    let Some(supplied) = authorization.strip_prefix("Bearer ") else {
        return false;
    };
    runinator_hash::constant_time_eq(supplied.as_bytes(), expected.as_bytes())
}

/// Verify a conventional `sha256=<hex>` (or bare hex) HMAC signature.
pub fn verify_hmac_sha256(secret: &str, body: &[u8], supplied: &str) -> bool {
    runinator_hash::verify_hmac_sha256_hex(secret.as_bytes(), body, supplied)
}

#[cfg(test)]
#[path = "authentication_tests.rs"]
mod tests;
