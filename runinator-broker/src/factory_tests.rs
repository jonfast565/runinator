use super::*;

fn config(backend: &str) -> BrokerClientConfig {
    BrokerClientConfig {
        backend: backend.into(),
        endpoint: "127.0.0.1:7070".into(),
        control_topic: "control".into(),
        agent_topic: Some("agent".into()),
        effect_topic: "effects".into(),
        infrastructure_effect_topic: "effects.infrastructure".into(),
        effect_result_topic: "effect-results".into(),
        client_id: "test".into(),
        relay_credential: Some("token".into()),
        wake_topic: Some("wake".into()),
        ingress_topic: Some("ingress".into()),
    }
}

#[test]
fn direct_adapter_configs_preserve_all_channel_names() {
    let config = config("kafka");
    let kafka = kafka_config(&config);
    assert_eq!(kafka.effect_topic, "effects");
    assert_eq!(kafka.infrastructure_effect_topic, "effects.infrastructure");
    assert_eq!(kafka.effect_result_topic, "effect-results");
    assert_eq!(kafka.agent_topic, "agent");
    assert_eq!(kafka.wake_topic, "wake");
    assert_eq!(kafka.ingress_topic, "ingress");
    let rabbit = rabbitmq_config(&config);
    assert_eq!(rabbit.effect_queue, "effects");
    assert_eq!(rabbit.effect_result_queue, "effect-results");
    assert_eq!(rabbit.agent_queue_prefix, "agent");
    assert_eq!(rabbit.wake_queue, "wake");
    assert_eq!(rabbit.ingress_queue, "ingress");
}

#[test]
fn direct_adapter_configs_allow_an_ingress_only_override() {
    let mut config = config("kafka");
    config.wake_topic = None;

    assert_eq!(kafka_config(&config).ingress_topic, "ingress");
    assert_eq!(rabbitmq_config(&config).ingress_queue, "ingress");
}

#[tokio::test]
async fn in_memory_build_is_instrumented_for_each_profile() {
    let config = config("in-memory");
    for profile in [
        BrokerConsumerProfile::WorkflowRuntime,
        BrokerConsumerProfile::Waker,
        BrokerConsumerProfile::IngressPublisher,
        BrokerConsumerProfile::Worker,
    ] {
        assert!(build_broker_client(&config, profile).await.is_ok());
    }
}

#[tokio::test]
async fn http_reports_invalid_endpoint() {
    let mut config = config("http");
    config.endpoint = "not a url".into();
    assert!(matches!(
        build_broker_client(&config, BrokerConsumerProfile::Worker).await,
        Err(BrokerBuildError::InvalidEndpoint { .. })
    ));
}

#[tokio::test]
async fn workflow_profile_rejects_blank_direct_effect_channel_before_connecting() {
    let mut config = config("kafka");
    config.effect_topic = " ".into();
    assert!(matches!(
        build_broker_client(&config, BrokerConsumerProfile::WorkflowRuntime).await,
        Err(BrokerBuildError::Capability { .. })
    ));
}
