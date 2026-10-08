use std::collections::HashMap;

use runinator_models::value::Value;
use serde::Deserialize;

runinator_provider_support::provider_parse_params!(crate::errors::INVALID_PARAMS);

mod claude_code_params;
pub(crate) use claude_code_params::ClaudeCodeParams;

mod codex_params;
pub(crate) use codex_params::CodexParams;

mod copilot_params;
pub(crate) use copilot_params::CopilotParams;

#[allow(unused_imports)]
pub(crate) use runinator_provider_metadata::ai::{
    default_binary, default_codex_binary, default_codex_sandbox, default_copilot_binary,
    default_effort, default_model, default_output_format,
};
