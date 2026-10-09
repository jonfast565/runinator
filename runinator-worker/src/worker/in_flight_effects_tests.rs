use super::*;

#[test]
fn duplicate_registration_preserves_the_first_execution() {
    let registry = Arc::new(InFlightEffects::default());
    let id = Uuid::new_v4();
    let execution = registry.register(id).unwrap();
    let token = execution.action.token.clone();
    assert!(registry.register(id).is_none());
    assert!(!token.is_cancelled());
    drop(execution);
    assert!(token.is_cancelled());
    assert!(registry.get(id).is_none());
    assert!(registry.register(id).is_some());
}

#[test]
fn completed_execution_unregisters_without_changing_its_outcome() {
    let registry = Arc::new(InFlightEffects::default());
    let id = Uuid::new_v4();
    let execution = registry.register(id).unwrap();
    let token = execution.action.token.clone();
    execution.finish();
    assert!(!token.is_cancelled());
    assert!(registry.snapshot().is_empty());
}

#[tokio::test]
async fn aborting_a_task_cancels_its_blocking_work_and_releases_the_id() {
    let registry = Arc::new(InFlightEffects::default());
    let id = Uuid::new_v4();
    let (started, ready) = tokio::sync::oneshot::channel();
    let task_registry = registry.clone();
    let task = tokio::spawn(async move {
        let execution = task_registry.register(id).unwrap();
        assert!(started.send(execution.action.token.clone()).is_ok());
        std::future::pending::<()>().await;
        execution.finish();
    });
    let token = ready.await.unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert!(token.is_cancelled());
    assert!(registry.get(id).is_none());
}

#[test]
fn primary_timeouts_settle_while_shutdown_cancellation_redelivers() {
    use runinator_models::runs::RunStatus;
    use std::sync::atomic::Ordering;
    let registry = Arc::new(InFlightEffects::default());
    let execution = registry.register(Uuid::new_v4()).unwrap();
    execution.action.token.cancel();
    assert!(!execution.action.should_redeliver(RunStatus::TimedOut));
    assert!(execution.action.should_redeliver(RunStatus::Canceled));
    assert!(execution.action.should_redeliver(RunStatus::Failed));
    execution
        .action
        .canceled_by_control
        .store(true, Ordering::Release);
    assert!(!execution.action.should_redeliver(RunStatus::Canceled));
}
