use super::*;
#[test]
fn clones_share_cancellation_and_new_tokens_are_independent() {
    let token = CancellationToken::new();
    let clone = token.clone();
    assert!(!clone.is_cancelled());
    token.cancel();
    assert!(clone.is_cancelled());
    assert!(!CancellationToken::new().is_cancelled());
}
