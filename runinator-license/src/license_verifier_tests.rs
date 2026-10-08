use super::*;
use chrono::{DateTime, Duration};
use ed25519_dalek::pkcs8::{EncodePrivateKey, EncodePublicKey};
use jsonwebtoken::Algorithm;
use jsonwebtoken::{EncodingKey, Header, encode};
use rand::rngs::OsRng;
use runinator_models::licensing::{LicenseClaims, LicenseState};
use runinator_models::licensing::{LicenseLimits, LicenseTier};

fn fixture() -> (LicenseVerifier, EncodingKey, String) {
    let signing = ed25519_dalek::SigningKey::generate(&mut OsRng);
    let private = signing.to_pkcs8_pem(Default::default()).unwrap();
    let public = signing
        .verifying_key()
        .to_public_key_pem(Default::default())
        .unwrap();
    let verifier =
        LicenseVerifier::from_ed25519_pem_keys([("test-key".into(), public.into_bytes())]).unwrap();
    let encoding = EncodingKey::from_ed_pem(private.as_bytes()).unwrap();
    (verifier, encoding, "test-key".into())
}

fn token(encoding: &EncodingKey, key_id: &str, installation_id: uuid::Uuid, exp: i64) -> String {
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(key_id.into());
    encode(
        &header,
        &LicenseClaims {
            schema_version: 1,
            license_id: uuid::Uuid::new_v4(),
            customer: "Test Customer".into(),
            installation_id,
            tier: LicenseTier::Team,
            limits: LicenseLimits::default(),
            iat: 1_700_000_000,
            nbf: 1_700_000_000,
            exp,
        },
        encoding,
    )
    .unwrap()
}

#[test]
fn verifies_installation_bound_license_and_grace_window() {
    let (verifier, encoding, key_id) = fixture();
    let installation_id = uuid::Uuid::new_v4();
    let expires = 1_800_000_000;
    let signed = token(&encoding, &key_id, installation_id, expires);

    let valid = verifier
        .verify(
            &signed,
            installation_id,
            DateTime::from_timestamp(expires - 1, 0).unwrap(),
        )
        .unwrap();
    assert_eq!(valid.state, LicenseState::Valid);

    let grace = verifier
        .verify(
            &signed,
            installation_id,
            DateTime::from_timestamp(expires + 60, 0).unwrap(),
        )
        .unwrap();
    assert_eq!(grace.state, LicenseState::Grace);
}

#[test]
fn rejects_a_license_for_another_installation() {
    let (verifier, encoding, key_id) = fixture();
    let signed = token(&encoding, &key_id, uuid::Uuid::new_v4(), 1_800_000_000);
    let error = verifier
        .verify(
            &signed,
            uuid::Uuid::new_v4(),
            DateTime::from_timestamp(1_700_000_001, 0).unwrap(),
        )
        .unwrap_err();
    assert!(error.contains("another installation"));
}

#[test]
fn evaluates_expiry_and_grace_boundaries() {
    let (verifier, encoding, key_id) = fixture();
    let installation_id = uuid::Uuid::new_v4();
    let expires = 1_800_000_000;
    let signed = token(&encoding, &key_id, installation_id, expires);
    let grace_end = expires + Duration::days(14).num_seconds();

    for (timestamp, expected) in [
        (expires, LicenseState::Valid),
        (expires + 1, LicenseState::Grace),
        (grace_end, LicenseState::Grace),
        (grace_end + 1, LicenseState::Restricted),
    ] {
        let status = verifier
            .verify(
                &signed,
                installation_id,
                DateTime::from_timestamp(timestamp, 0).unwrap(),
            )
            .unwrap();
        assert_eq!(status.state, expected);
        assert_eq!(status.expires_at.unwrap().timestamp(), expires);
        assert_eq!(status.grace_ends_at.unwrap().timestamp(), grace_end);
        assert_eq!(status.claims.unwrap().installation_id, installation_id);
    }
}

#[test]
fn rejects_unknown_keys_before_evaluating_claims() {
    let (_, encoding, key_id) = fixture();
    let installation_id = uuid::Uuid::new_v4();
    let signed = token(&encoding, &key_id, installation_id, i64::MAX);
    assert_eq!(
        LicenseVerifier::empty()
            .verify(
                &signed,
                installation_id,
                DateTime::from_timestamp(0, 0).unwrap()
            )
            .unwrap_err(),
        "unknown license key 'test-key'"
    );
}
