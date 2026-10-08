#[allow(unused_imports)]
use super::*;

#[derive(Deserialize)]
pub struct Create {
    pub(super) key: String,
}

impl runinator_platform::validation::Validate for Create {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        runinator_platform::validation::required_text("key", &self.key, 200)
    }
}
