//! Worker CLI mapping retains shared transport options and credential authority.
use super::*;

#[test]
fn relay_options_and_refreshed_credentials_reach_the_agent_runtime() {
    let mut config = config_from_args(
        CliArgs::try_parse_from([
            "worker",
            "--broker-mode",
            "relay",
            "--service-url",
            "https://example.test/prefix/",
            "--broker-relay-path",
            "custom/broker",
            "--api-key",
            "initial",
            "--broker-client-id",
            "worker-client",
        ])
        .unwrap(),
    )
    .unwrap();
    config.api_key = Some("refreshed".into());
    assert_eq!(
        config.broker_config().relay_credential.as_deref(),
        Some("refreshed")
    );
    let runtime = config.agent_runtime_config().unwrap();
    assert_eq!(runtime.service_url, "https://example.test/prefix/");
    assert_eq!(
        runtime.broker.endpoint,
        "wss://example.test/prefix/custom/broker"
    );
    assert_eq!(runtime.broker.client_id, "worker-client");
    assert_eq!(
        runtime.broker.relay_credential.as_deref(),
        Some("refreshed")
    );
    assert_eq!(runtime.api_key.as_deref(), Some("refreshed"));
    assert_eq!(config.broker.wake_topic, None);
}

#[test]
fn api_url_fallback_and_kafka_consumer_group_are_preserved() {
    let config = config_from_args(
        CliArgs::try_parse_from([
            "worker",
            "--broker-backend",
            "kafka",
            "--api-base-url",
            "https://example.test/",
            "--service-url",
            " ",
        ])
        .unwrap(),
    )
    .unwrap();
    assert_eq!(config.api_base_url, "https://example.test/");
    assert_eq!(config.broker_consumer_id, "runinator-workers");
    let config = config_from_args(
        CliArgs::try_parse_from(["worker", "--broker-consumer-id", "custom-workers"]).unwrap(),
    )
    .unwrap();
    assert_eq!(config.broker_consumer_id, "custom-workers");
}

#[test]
fn unknown_broker_mode_is_rejected_during_configuration() {
    let args = CliArgs::try_parse_from(["worker", "--broker-mode", "unknown"]).unwrap();
    assert!(config_from_args(args).is_err());
}

#[test]
fn provider_dll_search_paths_are_rejected() {
    assert!(CliArgs::try_parse_from(["worker", "--dll-path", "plugins"]).is_err());
}
