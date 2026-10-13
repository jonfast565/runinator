#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolchainConfig {
    pub executable: String,
    pub build_args: Vec<String>,
    pub run_args: Vec<String>,
}
