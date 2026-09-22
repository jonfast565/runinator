#[allow(unused_imports)]
use super::*;

#[derive(Deserialize)]
pub(crate) struct CopilotParams {
    #[serde(default = "default_copilot_binary")]
    pub binary: String,
    pub prompt: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub harnessed: bool,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub resume_session: Option<String>,
    #[serde(default)]
    pub session_slot: Option<String>,
    #[serde(default)]
    pub mission_mcp: bool,
    #[serde(default)]
    pub mission_id: Option<String>,
    #[serde(default)]
    pub allow_tools: Vec<String>,
    #[serde(default)]
    pub allow_urls: Vec<String>,
    #[serde(default)]
    pub available_tools: Vec<String>,
}
