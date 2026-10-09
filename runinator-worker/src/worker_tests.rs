use super::*;
use crate::events::NoopEventSink;
use runinator_broker_core::in_memory::InMemoryBroker;
use runinator_comm::ControlCommand;
use uuid::Uuid;

#[tokio::test]
async fn controls_use_the_registry_for_effect_cancellation_and_terminal_routing() {
    let registry = Arc::new(InFlightEffects::default());
    let canceled_id = Uuid::new_v4();
    let terminal_id = Uuid::new_v4();
    let canceled = registry.register(canceled_id).unwrap();
    let mut terminal = registry.register(terminal_id).unwrap();
    let receiver = terminal.take_terminal();
    let broker: Arc<dyn Broker> = Arc::new(InMemoryBroker::new());
    let events: Arc<dyn WorkerEventSink> = Arc::new(NoopEventSink);
    broker
        .publish_control(ControlCommand::for_effect(
            Uuid::new_v4(),
            canceled_id,
            ControlAction::Cancel,
        ))
        .await
        .unwrap();
    let delivery = broker.receive_control("controls").await.unwrap();
    handle_control_delivery(&broker, "controls", &registry, &events, delivery)
        .await
        .unwrap();
    assert!(canceled.action.token.is_cancelled());
    assert!(canceled.action.canceled_by_control.load(Ordering::Acquire));
    assert!(!terminal.action.token.is_cancelled());
    broker
        .publish_control(ControlCommand::for_terminal(
            Uuid::new_v4(),
            terminal_id,
            ProviderTerminalControl::Eof,
        ))
        .await
        .unwrap();
    let delivery = broker.receive_control("controls").await.unwrap();
    handle_control_delivery(&broker, "controls", &registry, &events, delivery)
        .await
        .unwrap();
    assert_eq!(receiver.try_recv().unwrap(), ProviderTerminalControl::Eof);
    canceled.finish();
    terminal.finish();
    assert!(registry.snapshot().is_empty());
}

#[test]
fn shutdown_cancels_every_registered_execution_without_marking_operator_cancellation() {
    let registry = Arc::new(InFlightEffects::default());
    let executions = [
        registry.register(Uuid::new_v4()).unwrap(),
        registry.register(Uuid::new_v4()).unwrap(),
    ];
    cancel_in_flight(&registry);
    for execution in &executions {
        assert!(execution.action.token.is_cancelled());
        assert!(!execution.action.canceled_by_control.load(Ordering::Acquire));
    }
}
