use std::time::Duration;

use runinator_broker_core::in_memory::InMemoryBroker;

use super::*;

#[tokio::test]
async fn bus_forwards_local_nudges_to_its_embedded_engine_signals() {
    let (local, _) = broadcast::channel(1);
    let signals = EmbeddedEngineSignals::new();
    let bus = EventBus::new(local, Arc::new(InMemoryBroker::new()))
        .with_embedded_engine_signals(Some(signals.clone()));

    nudge_workflow_vm(&bus);
    nudge_agent_directives(&bus);

    tokio::time::timeout(
        Duration::from_secs(1),
        signals.workflow_vm_notifier().notified(),
    )
    .await
    .expect("workflow VM nudge should reach the embedded engine");
    tokio::time::timeout(
        Duration::from_secs(1),
        signals.agent_directives_notifier().notified(),
    )
    .await
    .expect("agent directive nudge should reach the embedded engine");
}
