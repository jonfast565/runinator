#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseStatus {
    pub state: LicenseState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claims: Option<LicenseClaims>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grace_ends_at: Option<DateTime<Utc>>,
}

impl LicenseStatus {
    pub const fn personal() -> Self {
        Self {
            state: LicenseState::NotRequired,
            claims: None,
            expires_at: None,
            grace_ends_at: None,
        }
    }

    pub const fn missing() -> Self {
        Self {
            state: LicenseState::Missing,
            claims: None,
            expires_at: None,
            grace_ends_at: None,
        }
    }

    pub fn invalid() -> Self {
        Self {
            state: LicenseState::Invalid,
            claims: None,
            expires_at: None,
            grace_ends_at: None,
        }
    }

    pub fn effective_state(&self, now: DateTime<Utc>) -> LicenseState {
        if !matches!(
            self.state,
            LicenseState::Valid | LicenseState::Grace | LicenseState::Restricted
        ) {
            return self.state;
        }
        if self.expires_at.is_some_and(|expires| now <= expires) {
            return LicenseState::Valid;
        }
        if self
            .grace_ends_at
            .is_some_and(|grace_ends| now <= grace_ends)
        {
            return LicenseState::Grace;
        }
        LicenseState::Restricted
    }
}
