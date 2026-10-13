use crate::foreign_languages::ToolchainConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Explicit REXRAP foreign-code ABI; its context document remains the complete workflow context.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForeignInvocation {
    pub protocol: u8,
    pub toolchain: ToolchainConfig,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    pub max_output_bytes: usize,
}
