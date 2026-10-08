#[allow(unused_imports)]
use super::*;

pub(super) struct Spool {
    pub(super) file: tokio::fs::File,
    pub(super) path: tempfile::TempPath,
    pub(super) size: u64,
    pub(super) sha256: String,
}

impl Spool {
    pub(super) fn verify_digest(&self, expected: Option<&str>) -> Result<()> {
        let Some(expected) = expected else {
            return Ok(());
        };
        if expected.eq_ignore_ascii_case(&self.sha256) {
            return Ok(());
        }
        Err(BlobError::DigestMismatch {
            expected: expected.to_string(),
            actual: self.sha256.clone(),
        })
    }
}

#[cfg(test)]
#[path = "spool_tests.rs"]
mod tests;
