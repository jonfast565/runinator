//! CLI transport selection and host channel isolation.
use super::*;
use clap::{Args, FromArgMatches};

fn args(values: &[&str]) -> BrokerArgs {
    let command = BrokerArgs::augment_args(clap::Command::new("host"));
    BrokerArgs::from_arg_matches(&command.try_get_matches_from(values).unwrap()).unwrap()
}

#[test]
fn defaults_and_host_channel_opt_ins_are_preserved() {
    let args = args(&["host"]);
    for profile in [
        BrokerConsumerProfile::WorkflowRuntime,
        BrokerConsumerProfile::Worker,
        BrokerConsumerProfile::Waker,
        BrokerConsumerProfile::IngressPublisher,
    ] {
        let config = args.client_config("host-client", profile);
        assert_eq!(
            config,
            BrokerClientConfig::for_profile("host-client", profile)
        );
        assert_eq!(config.backend, "tcp");
        assert_eq!(config.endpoint, "127.0.0.1:7070");
        assert_eq!(config.client_id, "host-client");
        assert_eq!(config.effect_topic, "runinator.effects");
        assert_eq!(
            config.infrastructure_effect_topic,
            "runinator.effects.infrastructure"
        );
        assert_eq!(config.ingress_topic.as_deref(), Some("runinator.ingress"));
        assert_eq!(
            config.agent_topic.is_some(),
            matches!(
                profile,
                BrokerConsumerProfile::WorkflowRuntime | BrokerConsumerProfile::Worker
            )
        );
        assert_eq!(
            config.wake_topic.is_some(),
            profile != BrokerConsumerProfile::Worker
        );
        assert_eq!(
            args.connection("host-client", profile)
                .unwrap()
                .description()
                .unwrap(),
            "direct tcp @ 127.0.0.1:7070"
        );
    }
}

#[test]
fn relay_overrides_preserve_credentials_channels_and_url_prefixes() {
    let args = args(&[
        "host",
        "--broker-mode",
        "relay",
        "--service-url",
        "https://example.test/runinator/",
        "--api-key",
        "credential",
        "--broker-relay-path",
        "custom/broker",
        "--broker-ingress-topic",
        "custom.ingress",
        "--broker-wake-topic",
        "custom.wake",
        "--broker-agent-topic",
        "custom.agent",
    ]);
    let connection = args
        .connection("worker", BrokerConsumerProfile::Worker)
        .unwrap();
    let config = connection.client_config().unwrap();
    assert_eq!(config.backend, "ws");
    assert_eq!(
        config.endpoint,
        "wss://example.test/runinator/custom/broker"
    );
    assert_eq!(config.relay_credential.as_deref(), Some("credential"));
    assert_eq!(config.agent_topic.as_deref(), Some("custom.agent"));
    assert_eq!(config.ingress_topic.as_deref(), Some("custom.ingress"));
    assert_eq!(config.wake_topic, None);
    assert_eq!(
        args.client_config("waker", BrokerConsumerProfile::Waker)
            .wake_topic
            .as_deref(),
        Some("custom.wake")
    );
}

#[test]
fn invalid_modes_and_relay_urls_fail_before_connecting() {
    let invalid = args(&["host", "--broker-mode", "invalid"]);
    assert!(invalid
        .connection("host", BrokerConsumerProfile::Worker)
        .is_err());
    let invalid = args(&[
        "host",
        "--broker-mode",
        "relay",
        "--service-url",
        "ftp://example.test",
    ]);
    assert!(invalid
        .connection("host", BrokerConsumerProfile::Worker)
        .unwrap()
        .client_config()
        .is_err());
    let direct = args(&["host", "--service-url", "ftp://example.test"]);
    assert!(direct
        .connection("host", BrokerConsumerProfile::Worker)
        .unwrap()
        .client_config()
        .is_ok());
}
