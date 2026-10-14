use serde::{Deserialize, Serialize};

/// The SDK source version pinned into an immutable package archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageSdkSpec {
    pub version: String,
}
