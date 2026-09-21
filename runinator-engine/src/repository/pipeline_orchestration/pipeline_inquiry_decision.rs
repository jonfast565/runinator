/// which way a pending inquiry ([`PipelineMemberFailureMode::Inquire`]) was resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineInquiryDecision {
    /// fire the failed member's onward pipeline links (as `Continue` would have) and resume.
    Continue,
    /// settle the pipeline run `failed` now, without firing the failed member's onward links.
    Abort,
}
