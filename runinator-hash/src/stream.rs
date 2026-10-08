use crate::Sha256Hasher;
use std::io::{self, Read};
/// hashes a reader with a fixed 64 KiB buffer and retries interrupted reads.
pub fn sha256_reader(reader: &mut impl Read) -> io::Result<[u8; 32]> {
    let mut hasher = Sha256Hasher::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if count == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&buffer[..count]);
    }
}
