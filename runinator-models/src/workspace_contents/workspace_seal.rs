#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceSeal {
    pub revision_id: String,
}

impl runinator_platform::validation::Validate for WorkspaceSeal {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        if !runinator_hash::is_valid_hex(&self.revision_id) {
            return Err(runinator_platform::validation::ValidationError::new(
                "revision_id",
                "must be a 64-digit object identity",
            ));
        }
        Ok(())
    }
}
