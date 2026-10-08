//! secret literal recovery.
use super::*;

#[test]
fn uuid_backed_secret_splits_its_authored_path() {
    assert_eq!(
        secret_parts("secret+uuid://95cd92f0-f144-4bad-b06a-f811d3f2420a/acme/api/token"),
        Some(("acme", vec!["api", "token"]))
    );
}
