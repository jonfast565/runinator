use sha2::{Digest, Sha256};
/// incremental SHA-256 state; callers retain control of I/O and buffer sizes.
#[derive(Clone, Default)]
pub struct Sha256Hasher(Sha256);
impl Sha256Hasher {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn update(&mut self, bytes: impl AsRef<[u8]>) {
        self.0.update(bytes);
    }
    pub fn finalize(self) -> [u8; 32] {
        self.0.finalize().into()
    }
    pub fn finalize_hex(self) -> String {
        hex::encode(self.finalize())
    }
}
