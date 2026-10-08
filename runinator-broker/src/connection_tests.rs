use super::*;

fn config() -> BrokerClientConfig {
    BrokerClientConfig {
        backend: "tcp".into(),
        endpoint: "10.0.0.4:7070".into(),
        control_topic: "control".into(),
        agent_topic: Some("agent".into()),
        effect_topic: "effects".into(),
        infrastructure_effect_topic: "effects.infrastructure".into(),
        effect_result_topic: "effect-results".into(),
        client_id: "test".into(),
        relay_credential: Some("secret".into()),
        wake_topic: Some("wake".into()),
        ingress_topic: Some("ingress".into()),
    }
}

#[test]
fn direct_connection_keeps_its_backend_and_ignores_service_url() {
    let connection = select_broker_connection(
        BrokerConnectionMode::Direct,
        config(),
        "ftp://not-used.example.test",
        None,
    );

    let resolved = connection.client_config().unwrap();
    assert_eq!(resolved.backend, "tcp");
    assert_eq!(resolved.endpoint, "10.0.0.4:7070");
    assert_eq!(
        connection.description().unwrap(),
        "direct tcp @ 10.0.0.4:7070"
    );
}

#[test]
fn relay_connection_uses_websocket_and_preserves_path_prefix_and_credential() {
    let connection = select_broker_connection(
        BrokerConnectionMode::Relay,
        config(),
        "https://example.test/runinator/",
        None,
    );

    let resolved = connection.client_config().unwrap();
    assert_eq!(resolved.backend, "ws");
    assert_eq!(resolved.endpoint, "wss://example.test/runinator/ws/broker");
    assert_eq!(resolved.relay_credential.as_deref(), Some("secret"));
    assert_eq!(
        connection.description().unwrap(),
        "relay via wss://example.test/runinator/ws/broker"
    );
}

#[test]
fn relay_connection_rejects_a_non_http_service_url() {
    let connection = select_broker_connection(
        BrokerConnectionMode::Relay,
        config(),
        "ftp://example.test",
        None,
    );

    assert!(matches!(
        connection.client_config(),
        Err(BrokerBuildError::InvalidEndpoint { .. })
    ));
}

#[test]
fn connection_mode_round_trips_its_configuration_spelling() {
    for mode in [BrokerConnectionMode::Direct, BrokerConnectionMode::Relay] {
        assert_eq!(BrokerConnectionMode::parse(mode.as_str()), Some(mode));
    }
    assert_eq!(
        BrokerConnectionMode::parse(" RELAY "),
        Some(BrokerConnectionMode::Relay)
    );
    assert_eq!(BrokerConnectionMode::parse("other"), None);
}
