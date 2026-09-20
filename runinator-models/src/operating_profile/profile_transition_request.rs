#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileTransitionRequest {
    pub target: OperatingProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_password: Option<String>,
}

impl Validate for ProfileTransitionRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        optional_text(
            "admin_username",
            self.admin_username.as_deref(),
            SHORT_TEXT_MAX,
        )?;
        optional_text(
            "admin_password",
            self.admin_password.as_deref(),
            LONG_TEXT_MAX,
        )
    }
}
