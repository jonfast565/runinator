use crate::Sha256Hasher;
use std::io::{self, Read};
/// Hashes a reader with a fixed 64 KiB working buffer, retrying interrupted reads.
pub fn sha256_reader(reader: &mut (impl Read + ?Sized)) -> io::Result<[u8; 32]> {
    Ok(hash_reader(reader, None)?.expect("an unlimited hash cannot exceed its budget"))
}
/// Returns `None` when the byte budget is exceeded; callers retain their domain limit errors.
pub fn sha256_reader_bounded(
    reader: &mut (impl Read + ?Sized),
    max_bytes: u64,
) -> io::Result<Option<[u8; 32]>> {
    hash_reader(reader, Some(max_bytes))
}
fn hash_reader(
    reader: &mut (impl Read + ?Sized),
    limit: Option<u64>,
) -> io::Result<Option<[u8; 32]>> {
    let mut hasher = Sha256Hasher::new();
    let mut buffer = [0u8; 65536];
    let mut total = 0u64;
    loop {
        let capacity = limit
            .map(|limit| {
                limit
                    .saturating_sub(total)
                    .saturating_add(1)
                    .min(buffer.len() as u64) as usize
            })
            .unwrap_or(buffer.len());
        let count = match reader.read(&mut buffer[..capacity]) {
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if count == 0 {
            return Ok(Some(hasher.finalize()));
        }
        total = total.saturating_add(count as u64);
        if limit.is_some_and(|limit| total > limit) {
            return Ok(None);
        }
        hasher.update(&buffer[..count]);
    }
}
