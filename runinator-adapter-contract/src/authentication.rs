/// Verify a bearer credential without leaking a length-dependent early mismatch.
pub fn verify_bearer(expected: &str, authorization: &str) -> bool {
    let Some(supplied) = authorization.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq::constant_time_eq(supplied.as_bytes(), expected.as_bytes())
}

/// Verify a conventional `sha256=<hex>` (or bare hex) HMAC signature.
pub fn verify_hmac_sha256(secret: &str, body: &[u8], supplied: &str) -> bool {
    use hmac::{Hmac, KeyInit, Mac};
    let supplied = supplied.strip_prefix("sha256=").unwrap_or(supplied);
    if !supplied.len().is_multiple_of(2) {
        return false;
    }
    let Ok(expected) = (0..supplied.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&supplied[index..index + 2], 16))
        .collect::<Result<Vec<_>, _>>()
    else {
        return false;
    };
    let Ok(mut mac) = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&expected).is_ok()
}

#[cfg(test)]
#[path = "authentication_tests.rs"]
mod tests;
