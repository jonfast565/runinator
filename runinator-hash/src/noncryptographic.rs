/// stable FNV-1a over UTF-8, folded to a nonnegative 63-bit integer.
pub fn fnv1a_63(text: &str) -> i64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (hash & i64::MAX as u64) as i64
}

/// Polynomial byte hashing with a zero seed and wrapping 64-bit arithmetic.
/// Callers retain their existing multiplier and partition/bucket policy.
pub fn polynomial64(bytes: &[u8], multiplier: u64) -> u64 {
    bytes.iter().fold(0u64, |hash, byte| {
        hash.wrapping_mul(multiplier).wrapping_add(*byte as u64)
    })
}
