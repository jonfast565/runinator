use std::time::Duration;

use super::*;
#[tokio::test]
async fn embedded_signals_retain_one_pending_nudge_per_loop() {
    let signals = EmbeddedEngineSignals::new();
    signals.nudge_workflow_vm();
    signals.nudge_agent_directives();

    tokio::time::timeout(
        Duration::from_secs(1),
        signals.workflow_vm_notifier().notified(),
    )
    .await
    .expect("workflow VM nudge should retain a permit");
    tokio::time::timeout(
        Duration::from_secs(1),
        signals.agent_directives_notifier().notified(),
    )
    .await
    .expect("agent directive nudge should retain a permit");
}
