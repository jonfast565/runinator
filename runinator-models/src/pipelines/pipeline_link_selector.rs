use super::*;

/// which terminal state of a source member fires the link to the next member. mirrors the `on`
/// selector of a `chained` workflow trigger (`success` / `complete` / `failure`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineLinkSelector {
    /// fire only when the source run succeeds.
    #[default]
    Success,
    /// fire when the source run reaches any terminal state.
    Complete,
    /// fire only when the source run fails or times out.
    Failure,
}

impl PipelineLinkSelector {
    /// the chained-trigger `on` string this selector maps to.
    pub fn as_str(&self) -> &'static str {
        match self {
            PipelineLinkSelector::Success => "success",
            PipelineLinkSelector::Complete => "complete",
            PipelineLinkSelector::Failure => "failure",
        }
    }
}
