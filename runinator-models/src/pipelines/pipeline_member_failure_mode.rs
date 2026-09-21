use super::*;

/// what happens to the *pipeline run* when one of its member workflows fails, evaluated per graph
/// member (falling back to [`PipelineDefaults::default_failure_mode`] during import). Named after PowerShell's `$ErrorActionPreference`,
/// whose `Stop`/`Continue`/`SilentlyContinue`/`Inquire` values this mirrors one-for-one. Unlike
/// [`PipelineFailurePolicy`] (which only seeds a newly-drawn link's `on` selector), this is enforced
/// at runtime by the chaining/settlement orchestration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineMemberFailureMode {
    /// the failed member fires none of its outgoing links; the pipeline run still settles once
    /// every already-started member quiesces, and this failure counts toward that settlement.
    Stop,
    /// the failed member's outgoing links still fire per their own `on` selector (today's
    /// behavior), and this failure counts toward the pipeline run's settlement. the default, so an
    /// existing pipeline's behavior is unchanged by this setting's introduction.
    #[default]
    Continue,
    /// like `Continue`, but this member's failure alone does not fail the pipeline run's
    /// settlement (another member's `Stop`/`Continue` failure still can).
    SilentlyContinue,
    /// the failed member fires none of its outgoing links until a human resolves the pipeline
    /// run's pending inquiry (continue or abort); the pipeline run pauses (`approval_required`)
    /// rather than settling while the inquiry is open.
    Inquire,
}

impl PipelineMemberFailureMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            PipelineMemberFailureMode::Stop => "stop",
            PipelineMemberFailureMode::Continue => "continue",
            PipelineMemberFailureMode::SilentlyContinue => "silently_continue",
            PipelineMemberFailureMode::Inquire => "inquire",
        }
    }
}
