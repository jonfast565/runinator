use clap::Parser;

use crate::config::Config;

#[test]
fn config_parser_uses_local_development_defaults() {
    let config =
        crate::config::normalize_config(Config::try_parse_from(["runinator-waker"]).unwrap());

    assert_eq!(config.waker_consumer_group, "runinator-waker");
    assert!(config.waker_id.starts_with("waker-"));
    assert_eq!(config.max_wake_sleep_seconds, 20);
    assert_eq!(config.broker.broker_backend, "tcp");
    assert_eq!(config.broker.broker_endpoint, "127.0.0.1:7070");
    assert_eq!(config.broker.broker_mode, "direct");
    assert_eq!(config.broker.broker_wake_topic, "runinator.wake");
    assert_eq!(config.broker.broker_ingress_topic, "runinator.ingress");
    assert_eq!(config.broker_heartbeat_seconds, 10);
}

#[test]
fn config_parser_accepts_waker_and_broker_overrides() {
    let config = Config::try_parse_from([
        "runinator-waker",
        "--waker-consumer-group",
        "wake-workers",
        "--waker-id",
        "relay-1",
        "--max-wake-sleep-seconds",
        "5",
        "--broker-backend",
        "http",
        "--broker-endpoint",
        "127.0.0.1:9090",
        "--broker-client-id",
        "relay-1",
        "--broker-mode",
        "relay",
        "--service-url",
        "https://runinator.example.test/",
        "--api-key",
        "relay-key",
        "--broker-heartbeat-seconds",
        "5",
    ])
    .unwrap();

    assert_eq!(config.waker_consumer_group, "wake-workers");
    assert_eq!(config.waker_id, "relay-1");
    assert_eq!(config.max_wake_sleep_seconds, 5);
    assert_eq!(config.broker.broker_backend, "http");
    assert_eq!(config.broker.broker_endpoint, "127.0.0.1:9090");
    assert_eq!(config.broker_client_id, "relay-1");
    assert_eq!(config.broker.broker_mode, "relay");
    assert_eq!(
        config.broker.service_url.as_deref(),
        Some("https://runinator.example.test/")
    );
    assert_eq!(config.broker.api_key.as_deref(), Some("relay-key"));
    assert_eq!(config.broker_heartbeat_seconds, 5);
}

#[test]
fn config_parser_rejects_control_plane_options() {
    {
        let option = "--api-base-url";
        assert!(
            Config::try_parse_from(["runinator-waker", option, "unused"]).is_err(),
            "{option} must not be accepted by the broker-only waker"
        );
    }
}
