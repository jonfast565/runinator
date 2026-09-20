#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseClaims {
    pub schema_version: u32,
    pub license_id: Uuid,
    pub customer: String,
    pub installation_id: Uuid,
    pub tier: LicenseTier,
    #[serde(default)]
    pub limits: LicenseLimits,
    pub iat: i64,
    pub nbf: i64,
    pub exp: i64,
}
