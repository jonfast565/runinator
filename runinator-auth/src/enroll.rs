//! self-contained, single-use agent enrollment tokens and request proofs.

use runinator_hash::HmacSha256;
use uuid::Uuid;

const TOKEN_PREFIX: &str = "runi1";
const TOKEN_ID_BYTES: usize = 8;
const TOKEN_SECRET_BYTES: usize = 32;

/// A decoded enrollment token. It authenticates the service URL and tells a new agent where to
/// redeem the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollToken {
    pub token_id: String,
    pub secret: Vec<u8>,
    pub service_url: String,
    pub spki_pin: Option<String>,
    pub cluster_id: Uuid,
}

impl EnrollToken {
    pub fn generate(service_url: impl Into<String>, spki_pin: Option<String>) -> Self {
        let service_url = service_url.into();
        Self {
            token_id: runinator_platform::encoding::base64_url_encode(crate::random_secret(
                TOKEN_ID_BYTES,
            )),
            secret: crate::random_secret(TOKEN_SECRET_BYTES),
            cluster_id: Uuid::new_v5(
                &Uuid::NAMESPACE_URL,
                service_url.trim_end_matches('/').as_bytes(),
            ),
            service_url,
            spki_pin,
        }
    }

    pub fn encode(&self) -> String {
        let mut parts = vec![
            TOKEN_PREFIX.to_string(),
            self.token_id.clone(),
            runinator_platform::encoding::base64_url_encode(&self.secret),
            runinator_platform::encoding::base64_url_encode(self.service_url.as_bytes()),
        ];
        parts.push(
            self.spki_pin
                .as_deref()
                .map(|pin| runinator_platform::encoding::base64_url_encode(pin.as_bytes()))
                .unwrap_or_default(),
        );
        let mut binding = Vec::with_capacity(48);
        binding.extend_from_slice(self.cluster_id.as_bytes());
        binding.extend_from_slice(&self.binding_proof(self.cluster_id));
        parts.push(runinator_platform::encoding::base64_url_encode(binding));
        parts.join(".")
    }

    pub fn decode(raw: &str) -> Result<Self, String> {
        let parts = raw.split('.').collect::<Vec<_>>();
        if parts.len() != 6 || parts[0] != TOKEN_PREFIX {
            return Err("invalid enrollment token".to_string());
        }
        let token_id_bytes = runinator_platform::encoding::base64_url_decode(parts[1])
            .map_err(|_| "invalid enrollment token")?;
        let secret = runinator_platform::encoding::base64_url_decode(parts[2])
            .map_err(|_| "invalid enrollment token")?;
        let service_url = runinator_platform::encoding::base64_url_decode(parts[3])
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| "invalid enrollment token".to_string())?;
        let spki_pin = parts
            .get(4)
            .filter(|encoded| !encoded.is_empty())
            .map(|encoded| runinator_platform::encoding::base64_url_decode(encoded))
            .transpose()
            .ok()
            .flatten()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        let binding = runinator_platform::encoding::base64_url_decode(parts[5])
            .map_err(|_| "invalid enrollment token")?;
        if binding.len() != 48 {
            return Err("invalid enrollment token".to_string());
        }
        let cluster_id =
            Uuid::from_slice(&binding[..16]).map_err(|_| "invalid enrollment token".to_string())?;
        let token = Self {
            token_id: parts[1].to_string(),
            secret,
            service_url,
            spki_pin,
            cluster_id,
        };
        if !token.verify_binding(cluster_id, &binding[16..]) {
            return Err("invalid enrollment token".to_string());
        }
        if token_id_bytes.len() != TOKEN_ID_BYTES
            || token.secret.len() != TOKEN_SECRET_BYTES
            || token.service_url.is_empty()
        {
            return Err("invalid enrollment token".to_string());
        }
        Ok(token)
    }

    /// authenticate the exact serialized enrollment request. the secret itself never crosses the
    /// wire; changing even one requested label invalidates the proof.
    pub fn proof(&self, canonical_request: &[u8]) -> Vec<u8> {
        let mut mac = HmacSha256::new(&self.secret);
        mac.update(canonical_request);
        mac.finalize().to_vec()
    }

    pub fn verify_proof(&self, canonical_request: &[u8], proof: &[u8]) -> bool {
        let mut mac = HmacSha256::new(&self.secret);
        mac.update(canonical_request);
        mac.verify(proof)
    }

    fn binding_proof(&self, cluster_id: Uuid) -> Vec<u8> {
        self.binding_mac(cluster_id).finalize().to_vec()
    }

    fn binding_mac(&self, cluster_id: Uuid) -> HmacSha256 {
        let mut mac = HmacSha256::new(&self.secret);
        mac.update(b"runinator-enrollment-binding-v1\0");
        mac.update(cluster_id.as_bytes());
        mac.update(self.service_url.as_bytes());
        mac.update(b"\0");
        if let Some(pin) = self.spki_pin.as_deref() {
            mac.update(pin.as_bytes());
        }
        mac
    }

    fn verify_binding(&self, cluster_id: Uuid, proof: &[u8]) -> bool {
        self.binding_mac(cluster_id).verify(proof)
    }
}

#[cfg(test)]
#[path = "enroll_tests.rs"]
mod tests;
