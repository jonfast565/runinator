use super::SecretCipher;

#[test]
fn round_trips_with_a_key() {
    let cipher = SecretCipher::new("runinator-key");
    let plaintext = b"super-secret-token";
    let ciphertext = cipher.encrypt(plaintext);
    assert_ne!(
        ciphertext, plaintext,
        "ciphertext should differ from plaintext"
    );
    assert_eq!(cipher.decrypt(&ciphertext), plaintext);
}

#[test]
fn empty_key_is_identity() {
    let cipher = SecretCipher::new("");
    let plaintext = b"plain";
    assert_eq!(cipher.encrypt(plaintext), plaintext);
    assert_eq!(cipher.decrypt(plaintext), plaintext);
}

#[test]
fn secondary_key_decrypts_after_rotation() {
    let plaintext = b"super-secret-token";
    // a value written before rotation, tagged with the old key.
    let old = SecretCipher::new("old-key");
    let stored = old.encrypt(plaintext);

    // after rotation the new key is primary; the old key rides along as a secondary.
    let rotated = SecretCipher::with_secondaries("new-key", ["old-key"]);
    assert_eq!(
        rotated.decrypt(&stored),
        plaintext,
        "pre-rotation value must decrypt during the overlap window"
    );

    // new writes are tagged with the primary, so the old-only cipher can no longer recover them.
    let fresh = rotated.encrypt(plaintext);
    assert_ne!(old.decrypt(&fresh), plaintext);
}

#[test]
fn retiring_the_old_key_drops_pre_rotation_values() {
    let plaintext = b"super-secret-token";
    let stored = SecretCipher::new("old-key").encrypt(plaintext);
    // once the secondary is gone the authenticated value can no longer be opened: try_decrypt reports
    // the failure rather than returning garbage.
    let retired = SecretCipher::new("new-key");
    assert_eq!(retired.try_decrypt(&stored), None);
    assert!(retired.decrypt(&stored).is_empty());
}

#[test]
fn tampered_ciphertext_is_rejected() {
    let cipher = SecretCipher::new("runinator-key");
    let mut stored = cipher.encrypt(b"super-secret-token");
    // flip a bit in the ciphertext body; the poly1305 tag must reject it.
    let last = stored.len() - 1;
    stored[last] ^= 0x01;
    assert_eq!(cipher.try_decrypt(&stored), None);
}

#[test]
fn encryption_is_randomized_per_call() {
    let cipher = SecretCipher::new("runinator-key");
    // a fresh nonce per seal means identical plaintext yields distinct ciphertext.
    assert_ne!(cipher.encrypt(b"value"), cipher.encrypt(b"value"));
}

#[test]
fn needs_reencrypt_flags_foreign_keys() {
    let primary = SecretCipher::with_secondaries("new-key", ["old-key"]);
    // sealed by the old (secondary) key -> must be re-sealed with the primary.
    let old_sealed = SecretCipher::new("old-key").encrypt(b"value");
    assert!(primary.needs_reencrypt(&old_sealed));
    // already sealed by the primary key -> left untouched.
    let fresh = primary.encrypt(b"value");
    assert!(!primary.needs_reencrypt(&fresh));
    // unsupported headerless values are never read or rewritten.
    assert!(!primary.needs_reencrypt(b"\x01\x02\x03plain-ish"));
}

#[test]
fn headerless_values_are_rejected_outside_identity_mode() {
    let cipher = SecretCipher::new("runinator-key");
    assert_eq!(cipher.try_decrypt(b"headerless-secret"), None);
    assert!(cipher.decrypt(b"headerless-secret").is_empty());
}

#[test]
fn encrypt_tags_value_with_primary_key() {
    let cipher = SecretCipher::with_secondaries("primary", ["previous"]);
    let stored = cipher.encrypt(b"value");
    // sealed values start with the aead magic header, and a secondary-only cipher cannot open them.
    assert_eq!(&stored[..4], b"RAE1");
    assert_eq!(SecretCipher::new("previous").try_decrypt(&stored), None);
}

#[test]
fn unknown_key_id_falls_back_to_configured_keys() {
    let cipher = SecretCipher::with_secondaries("new-key", ["", "old-key"]);
    let mut stored = SecretCipher::new("old-key").encrypt(b"value");
    // the key id is a lookup hint; authentication still determines whether the key can open it.
    stored[4..8].fill(0);
    assert_eq!(cipher.try_decrypt(&stored), Some(b"value".to_vec()));
}

#[test]
fn identity_primary_can_open_secondary_values_without_requesting_reencryption() {
    let cipher = SecretCipher::with_secondaries("", ["", "old-key"]);
    let stored = SecretCipher::new("old-key").encrypt(b"value");
    assert_eq!(cipher.try_decrypt(&stored), Some(b"value".to_vec()));
    assert!(!cipher.needs_reencrypt(&stored));
    assert_eq!(cipher.encrypt(b"plain"), b"plain");
}

#[test]
fn truncated_headers_are_rejected_without_panicking() {
    let cipher = SecretCipher::new("key");
    let stored = cipher.encrypt(b"value");
    for length in 0..20 {
        assert!(!SecretCipher::is_sealed(&stored[..length]));
        assert_eq!(cipher.try_decrypt(&stored[..length]), None);
        assert!(!cipher.needs_reencrypt(&stored[..length]));
    }
}
