//! byte ranges, the random-access half of the store.
//!
//! Parse one `bytes=` range in one of the three forms S3 supports.
//! Reject multi-range requests. Returning only one of two requested ranges could corrupt the
//! caller's result.

use std::fmt;

use crate::errors::BlobError;

mod byte_range;
pub use self::byte_range::ByteRange;

/// concrete offsets into an object of known size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedRange {
    pub start: u64,
    pub length: u64,
    pub total: u64,
}

impl ResolvedRange {
    /// the inclusive last byte this range covers.
    pub fn last(&self) -> u64 {
        self.start + self.length - 1
    }

    /// the `Content-Range` header value for a 206 response.
    pub fn content_range(&self) -> String {
        format!("bytes {}-{}/{}", self.start, self.last(), self.total)
    }
}

#[cfg(test)]
#[path = "range_tests.rs"]
mod range_tests;
