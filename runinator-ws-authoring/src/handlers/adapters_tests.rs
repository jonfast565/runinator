//! adapter configuration, authentication, and identity validation.

use std::collections::BTreeMap;

use super::*;
use runinator_models::{
    json,
    orchestration::{
        AdapterAuthentication, AdapterAuthenticationKind, AdapterConfigurationField,
        AdapterKindMetadata, AdapterTransport,
    },
    types::RuninatorType,
    value::Value,
};
use runinator_ws_core::models::AdapterApplyRequest;
use uuid::Uuid;

fn identity_metadata(fields: &[&str]) -> AdapterKindMetadata {
    AdapterKindMetadata {
        kind: "test".into(),
        version: "1".into(),
        display_name: "Test".into(),
        description: None,
        fields: vec![],
        polling_fields: vec![],
        event_names: vec![],
        canonical_pointers: vec![],
        capabilities: vec![],
        polling_authentication: vec![],
        polling_secret_fields: vec![],
        execution_profile_scopes: vec![],
        execution_profile_required_labels: BTreeMap::new(),
        identity_fields: fields.iter().map(|value| (*value).into()).collect(),
        scope_template: None,
        setup_instructions: vec![],
    }
}

#[test]
fn generic_identity_projection_ignores_non_identity_configuration() {
    let first = json!({
        "delivery_id_pointer": "/delivery",
        "scope_pointer": "/tenant",
        "correlation_pointer": "/subject/id",
        "event_pointer": "/event"
    });
    let second = json!({
        "delivery_id_pointer": "/delivery",
        "scope_pointer": "/tenant",
        "correlation_pointer": "/subject/id",
        "event_pointer": "/kind",
        "payload_pointer": "/payload"
    });
    let metadata = identity_metadata(&[
        "delivery_id_pointer",
        "scope_pointer",
        "correlation_pointer",
    ]);
    assert_eq!(
        identity_projection(&metadata, &first),
        identity_projection(&metadata, &second)
    );
}

#[test]
fn identity_projection_tracks_generic_pointers_and_jira_instance() {
    let generic = identity_metadata(&[
        "delivery_id_pointer",
        "scope_pointer",
        "correlation_pointer",
    ]);
    assert_ne!(
        identity_projection(
            &generic,
            &json!({
                "delivery_id_pointer": "/delivery",
                "scope_pointer": "/tenant",
                "correlation_pointer": "/subject/id"
            })
        ),
        identity_projection(
            &generic,
            &json!({
                "delivery_id_pointer": "/delivery",
                "scope_pointer": "/tenant",
                "correlation_pointer": "/new/id"
            })
        )
    );
    let jira = identity_metadata(&["instance_id"]);
    assert_ne!(
        identity_projection(&jira, &json!({ "instance_id": "first" })),
        identity_projection(&jira, &json!({ "instance_id": "second" }))
    );
}

#[test]
fn adapter_configuration_is_validated_against_kind_metadata() {
    let metadata = AdapterKindMetadata {
        kind: "example".into(),
        version: "1".into(),
        display_name: "Example".into(),
        description: None,
        fields: vec![AdapterConfigurationField {
            name: "pointer".into(),
            value_type: RuninatorType::String,
            required: true,
            secret: false,
            description: None,
            default: Value::Null,
        }],
        polling_fields: vec![],
        event_names: vec![],
        canonical_pointers: vec![],
        capabilities: vec![],
        setup_instructions: vec![],
        polling_authentication: vec![AdapterAuthenticationKind::Secrets],
        polling_secret_fields: vec![],
        execution_profile_scopes: vec![],
        execution_profile_required_labels: BTreeMap::new(),
        identity_fields: vec![],
        scope_template: None,
    };
    let request = AdapterApplyRequest {
        name: "adapter".into(),
        kind: "example".into(),
        kind_version: "1".into(),
        transport: AdapterTransport::Webhook,
        configuration: json!({ "pointer": 42 }),
        authentication: AdapterAuthentication::default(),
        identity_configuration: Value::Null,
        expected_revision: None,
    };
    assert!(
        validate_definition(&request, &metadata)
            .unwrap_err()
            .contains("declared type")
    );
}

#[test]
fn polling_uses_transport_specific_configuration() {
    let metadata = AdapterKindMetadata {
        kind: "github".into(),
        version: "1".into(),
        display_name: "GitHub".into(),
        description: None,
        fields: vec![],
        polling_fields: vec![
            AdapterConfigurationField {
                name: "repositories".into(),
                value_type: RuninatorType::array(RuninatorType::String),
                required: true,
                secret: false,
                description: None,
                default: Value::Null,
            },
            AdapterConfigurationField {
                name: "poll_interval_seconds".into(),
                value_type: RuninatorType::Integer,
                required: false,
                secret: false,
                description: None,
                default: 60.into(),
            },
        ],
        event_names: vec![],
        canonical_pointers: vec![],
        capabilities: vec![],
        setup_instructions: vec![],
        polling_authentication: vec![
            AdapterAuthenticationKind::ExecutionProfile,
            AdapterAuthenticationKind::Secrets,
        ],
        polling_secret_fields: vec![AdapterConfigurationField {
            name: "access_token".into(),
            value_type: RuninatorType::String,
            required: true,
            secret: true,
            description: None,
            default: Value::Null,
        }],
        execution_profile_scopes: vec!["github".into()],
        execution_profile_required_labels: BTreeMap::from([("runner".into(), "desktop".into())]),
        identity_fields: vec!["repositories".into()],
        scope_template: None,
    };
    let github = AdapterApplyRequest {
        name: "GitHub poller".into(),
        kind: "github".into(),
        kind_version: "1".into(),
        transport: AdapterTransport::Polling,
        configuration: json!({
            "repositories": ["octo/example"],
            "poll_interval_seconds": 60
        }),
        authentication: AdapterAuthentication::ExecutionProfile {
            profile: runinator_models::execution_profiles::ExecutionProfileBinding::resolved(
                Uuid::new_v4(),
                "github-cli",
            ),
            required_labels: BTreeMap::from([("runner".into(), "desktop".into())]),
            required_scopes: vec![],
        },
        identity_configuration: Value::Null,
        expected_revision: None,
    };
    assert!(validate_definition(&github, &metadata).is_ok());
    assert!(matches!(
        authentication_for_kind(&github, &metadata),
        AdapterAuthentication::ExecutionProfile { required_scopes, .. }
            if required_scopes == ["github"]
    ));

    let mut token_authenticated = github;
    token_authenticated.authentication = AdapterAuthentication::Secrets {
        secret_bindings: BTreeMap::from([("access_token".into(), Uuid::new_v4())]),
    };
    assert!(validate_definition(&token_authenticated, &metadata).is_ok());

    token_authenticated.authentication = AdapterAuthentication::default();
    assert!(
        validate_definition(&token_authenticated, &metadata)
            .unwrap_err()
            .contains("access_token")
    );

    let unsupported = AdapterApplyRequest {
        name: "Unsupported poller".into(),
        kind: "generic_webhook".into(),
        kind_version: "1".into(),
        transport: AdapterTransport::Polling,
        configuration: json!({ "poll_interval_seconds": 60 }),
        authentication: AdapterAuthentication::default(),
        identity_configuration: Value::Null,
        expected_revision: None,
    };
    let unsupported_metadata = identity_metadata(&[]);
    assert!(
        validate_definition(&unsupported, &unsupported_metadata)
            .unwrap_err()
            .contains("does not support")
    );
}

#[tokio::test]
async fn invalid_draft_is_rejected_before_consulting_the_host() {
    // no token means consulting this client would produce a configuration error.
    let host = HttpAdapterHostClient::new("http://127.0.0.1:1".into(), None);
    let kind = identity_metadata(&[]);
    let request = AdapterApplyRequest {
        name: " ".into(),
        kind: kind.kind.clone(),
        kind_version: kind.version.clone(),
        transport: AdapterTransport::Webhook,
        configuration: json!({}),
        authentication: AdapterAuthentication::default(),
        identity_configuration: Value::Null,
        expected_revision: None,
    };
    assert_eq!(
        validate_with_host(&host, &request, &kind)
            .await
            .unwrap_err(),
        "adapter name is required"
    );
}
