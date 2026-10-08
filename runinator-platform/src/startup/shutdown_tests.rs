use super::*;

#[tokio::test]
async fn explicit_trigger_releases_all_waiters() {
    let shutdown = Shutdown::new();
    let first = shutdown.clone();
    let second = shutdown.clone();
    let a = tokio::spawn(async move { first.cancelled().await });
    let b = tokio::spawn(async move { second.cancelled().await });
    tokio::task::yield_now().await;
    shutdown.trigger();
    a.await.unwrap();
    b.await.unwrap();
}

#[tokio::test]
async fn cancellation_remains_visible_to_late_waiters_and_clones() {
    let shutdown = Shutdown::new();
    let clone = shutdown.clone();
    assert!(!clone.is_cancelled());
    shutdown.trigger();
    shutdown.trigger();
    assert!(clone.is_cancelled());
    tokio::time::timeout(std::time::Duration::from_secs(1), clone.cancelled())
        .await
        .expect("late waiter should observe cancellation without another notification");
}
