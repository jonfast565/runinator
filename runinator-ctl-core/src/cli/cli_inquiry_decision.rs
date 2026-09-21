use super::*;

/// CLI-facing decision for a pipeline run's open `inquire` pause.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
pub enum CliInquiryDecision {
    #[default]
    Continue,
    Abort,
}

impl CliInquiryDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            CliInquiryDecision::Continue => "continue",
            CliInquiryDecision::Abort => "abort",
        }
    }
}
