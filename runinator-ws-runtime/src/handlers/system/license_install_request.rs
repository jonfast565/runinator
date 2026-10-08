use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::required_text;

#[derive(Debug, serde::Deserialize)]
pub struct LicenseInstallRequest {
    pub token: String,
}

impl Validate for LicenseInstallRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        required_text("token", &self.token, LONG_TEXT_MAX)
    }
}
