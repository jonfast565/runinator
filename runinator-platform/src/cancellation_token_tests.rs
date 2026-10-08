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

#[tokio::test]
async fn async_waiters_share_sticky_cancellation_with_blocking_observers() {
    let token = CancellationToken::new();
    let mut waiters = Vec::new();
    for _ in 0..8 {
        let token = token.clone();
        waiters.push(tokio::spawn(async move { token.cancelled().await }));
    }
    tokio::task::yield_now().await;
    token.cancel();
    assert!(token.is_cancelled());
    for waiter in waiters {
        tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
            .await
            .unwrap()
            .unwrap();
    }
    tokio::time::timeout(std::time::Duration::from_millis(10), token.cancelled())
        .await
        .unwrap();
}

#[tokio::test]
async fn cancelling_a_wait_does_not_consume_the_cancellation_state() {
    let token = CancellationToken::new();
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(1), token.cancelled())
            .await
            .is_err()
    );
    assert!(token.0.waiters.lock().unwrap().is_empty());
    token.cancel();
    tokio::time::timeout(std::time::Duration::from_millis(10), token.cancelled())
        .await
        .unwrap();
}

#[tokio::test]
async fn registration_and_cancellation_can_race_without_losing_a_wakeup() {
    for _ in 0..100 {
        let token = CancellationToken::new();
        let waiter_token = token.clone();
        let waiter = tokio::spawn(async move { waiter_token.cancelled().await });
        token.cancel();
        tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
            .await
            .unwrap()
            .unwrap();
    }
}
