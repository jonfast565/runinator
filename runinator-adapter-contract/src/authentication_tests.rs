//! covers bearer syntax and HMAC signature compatibility.

use super::*;

#[test]
fn bearer_requires_exact_prefix_and_credential() {
    assert!(verify_bearer("token", "Bearer token"));
    assert!(verify_bearer("", "Bearer "));
    for authorization in [
        "token",
        "bearer token",
        "Bearer",
        "Bearer token ",
        "Bearer other",
    ] {
        assert!(!verify_bearer("token", authorization));
    }
}

#[test]
fn hmac_accepts_bare_prefixed_and_uppercase_hex() {
    // rfc 4231 test case 2.
    let signature = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
    for supplied in [
        signature.to_owned(),
        format!("sha256={signature}"),
        signature.to_ascii_uppercase(),
    ] {
        assert!(verify_hmac_sha256(
            "Jefe",
            b"what do ya want for nothing?",
            &supplied
        ));
        assert!(!verify_hmac_sha256(
            "other",
            b"what do ya want for nothing?",
            &supplied
        ));
        assert!(!verify_hmac_sha256("Jefe", b"changed body", &supplied));
    }
}

#[test]
fn hmac_rejects_invalid_ascii_signatures() {
    for supplied in ["", "0", "00", "gg", "sha256=", "SHA256=00", &"0".repeat(64)] {
        assert!(!verify_hmac_sha256("secret", b"body", supplied));
    }
}
