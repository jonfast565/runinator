#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrchestrationDebugControl {
    pub paused: bool,
    pub steps: i64,
}

impl runinator_platform::validation::Validate for OrchestrationDebugControl {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        if !(0..=1).contains(&self.steps) || (!self.paused && self.steps != 0) {
            return Err(runinator_platform::validation::ValidationError::new(
                "steps",
                "must be zero or one; stepping requires pause",
            ));
        }
        Ok(())
    }
}
