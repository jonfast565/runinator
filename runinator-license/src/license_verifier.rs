use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use runinator_models::licensing::{LicenseClaims, LicenseState, LicenseStatus};
use std::collections::BTreeMap;

/// Verify signed license tokens against a rotatable public-key set.
pub struct LicenseVerifier {
    keys: BTreeMap<String, DecodingKey>,
    grace: Duration,
}

impl LicenseVerifier {
    const DEFAULT_GRACE: Duration = Duration::days(14);

    pub fn empty() -> Self {
        Self {
            keys: BTreeMap::new(),
            grace: Self::DEFAULT_GRACE,
        }
    }

    pub fn from_json_keys(value: &str) -> Result<Self, String> {
        let keys: BTreeMap<String, String> =
            serde_json::from_str(value).map_err(|error| error.to_string())?;
        Self::from_ed25519_pem_keys(keys.into_iter().map(|(id, pem)| (id, pem.into_bytes())))
    }

    pub fn from_ed25519_pem_keys(
        keys: impl IntoIterator<Item = (String, Vec<u8>)>,
    ) -> Result<Self, String> {
        let keys = keys
            .into_iter()
            .map(|(id, pem)| DecodingKey::from_ed_pem(&pem).map(|key| (id, key)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            keys,
            grace: Self::DEFAULT_GRACE,
        })
    }

    pub fn verify(
        &self,
        token: &str,
        installation_id: uuid::Uuid,
        now: DateTime<Utc>,
    ) -> Result<LicenseStatus, String> {
        let claims = self.decode_claims(token)?;
        self.evaluate_claims(claims, installation_id, now)
    }

    fn decode_claims(&self, token: &str) -> Result<LicenseClaims, String> {
        let header = decode_header(token).map_err(|error| error.to_string())?;
        let key_id = header
            .kid
            .ok_or_else(|| "license is missing its key id".to_string())?;
        let key = self
            .keys
            .get(&key_id)
            .ok_or_else(|| format!("unknown license key '{key_id}'"))?;
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.validate_exp = false;
        validation.validate_nbf = false;
        validation.required_spec_claims.clear();
        decode::<LicenseClaims>(token, key, &validation)
            .map(|data| data.claims)
            .map_err(|error| error.to_string())
    }

    fn evaluate_claims(
        &self,
        claims: LicenseClaims,
        installation_id: uuid::Uuid,
        now: DateTime<Utc>,
    ) -> Result<LicenseStatus, String> {
        if claims.schema_version != 1 {
            return Err(format!(
                "unsupported license schema {}",
                claims.schema_version
            ));
        }
        if claims.installation_id != installation_id {
            return Err("license belongs to another installation".into());
        }
        if now.timestamp() < claims.nbf {
            return Err("license is not valid yet".into());
        }
        let expires_at = DateTime::from_timestamp(claims.exp, 0)
            .ok_or_else(|| "license expiry is invalid".to_string())?;
        let grace_ends_at = expires_at + self.grace;
        let mut status = LicenseStatus {
            state: LicenseState::Valid,
            claims: Some(claims),
            expires_at: Some(expires_at),
            grace_ends_at: Some(grace_ends_at),
        };
        status.state = status.effective_state(now);
        Ok(status)
    }
}

#[cfg(test)]
#[path = "license_verifier_tests.rs"]
mod tests;
