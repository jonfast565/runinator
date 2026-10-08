#[allow(unused_imports)]
use super::*;

#[derive(Debug, Deserialize)]
pub struct PipelineRexRapRequest {
    pub source: String,
}

impl runinator_platform::validation::Validate for PipelineRexRapRequest {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        runinator_platform::validation::required_text("source", &self.source, 2 * 1024 * 1024)?;
        runinator_platform::validation::bounded_text("source", &self.source, 2 * 1024 * 1024)
    }
}
