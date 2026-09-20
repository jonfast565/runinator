use runinator_models::validation::{LONG_TEXT_MAX, Validate, ValidationError, required_text};

#[derive(Debug, serde::Deserialize)]
pub struct LicenseInstallRequest {
    pub token: String,
}

impl Validate for LicenseInstallRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        required_text("token", &self.token, LONG_TEXT_MAX)
    }
}
