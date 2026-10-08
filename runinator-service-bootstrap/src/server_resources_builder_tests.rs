use super::*;

#[tokio::test]
async fn builds_only_requested_process_resources() {
    let resources = ServerResources::builder("Bootstrap test")
        .broker(
            BrokerClientConfig {
                backend: "in-memory".into(),
                endpoint: String::new(),
                control_topic: "control".into(),
                agent_topic: None,
                effect_topic: "effects".into(),
                infrastructure_effect_topic: "effects.infrastructure".into(),
                effect_result_topic: "effect-results".into(),
                client_id: "test".into(),
                relay_credential: None,
                wake_topic: None,
                ingress_topic: None,
            },
            BrokerConsumerProfile::Worker,
        )
        .build()
        .await
        .unwrap();
    assert!(resources.broker().is_some());
    assert!(resources.blobs().is_none());
    assert!(resources.database().is_none());
}
