use crate::HmacSha256;
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    constant_time_eq::constant_time_eq(left, right)
}
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new(key);
    mac.update(data);
    mac.finalize()
}
/// verifies bare or `sha256=` hexadecimal signatures without slicing untrusted UTF-8.
pub fn verify_hmac_sha256_hex(key: &[u8], data: &[u8], signature: &str) -> bool {
    let Some(expected) = crate::parse_hex(signature.strip_prefix("sha256=").unwrap_or(signature))
    else {
        return false;
    };
    let mut mac = HmacSha256::new(key);
    mac.update(data);
    mac.verify(&expected)
}
