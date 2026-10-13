//! Provider metadata validation order and authentication errors.

use super::*;

fn provider(action: ActionMetadata) -> ProviderMetadata {
    ProviderMetadata {
        name: "fixture".into(),
        actions: vec![action],
        metadata: Default::default(),
    }
}

#[test]
fn parameter_errors_precede_authentication_errors() {
    let mut metadata = provider(
        ActionMetadata::new("run", "run")
            .with_parameters(vec![ParameterMetadata::optional("", RuninatorType::String)])
            .with_authentication(ActionAuthenticationMetadata::required(Vec::new())),
    );
    assert_eq!(
        validate_provider_metadata(&metadata).unwrap_err(),
        "provider 'fixture.run' has a parameter without a name"
    );

    metadata.actions[0].parameters[0].name = "token".into();
    assert_eq!(
        validate_provider_metadata(&metadata).unwrap_err(),
        "provider 'fixture.run' authentication must declare at least one alternative"
    );

    metadata.actions[0].authentication = None;
    assert!(validate_provider_metadata(&metadata).is_ok());
}

#[test]
fn authentication_alternatives_are_validated_in_author_order() {
    let mut metadata = provider(ActionMetadata::new("run", "run").with_authentication(
        ActionAuthenticationMetadata::required(vec![
            ActionAuthenticationAlternative::ExecutionProfile,
            ActionAuthenticationAlternative::LocalMachine,
            ActionAuthenticationAlternative::LocalMachine,
        ]),
    ));
    assert_eq!(
        validate_provider_metadata(&metadata).unwrap_err(),
        "provider 'fixture.run' requires an execution profile but the provider does not support one"
    );

    metadata.metadata.execution_profile = ExecutionProfileSupport::Subprocess;
    assert_eq!(
        validate_provider_metadata(&metadata).unwrap_err(),
        "provider 'fixture.run' has a duplicate authentication alternative"
    );
}

#[test]
fn repeated_secret_names_precede_invalid_secret_references() {
    let metadata = provider(
        ActionMetadata::new("run", "run")
            .with_parameters(vec![
                ParameterMetadata::optional("token", RuninatorType::String).secret(),
            ])
            .with_authentication(ActionAuthenticationMetadata::required(vec![
                ActionAuthenticationAlternative::secrets(["token", "token", "missing"]),
            ])),
    );
    assert_eq!(
        validate_provider_metadata(&metadata).unwrap_err(),
        "provider 'fixture.run' repeats secret parameter 'token' in one authentication alternative"
    );
}

#[test]
fn nullable_string_credentials_preserve_authentication_and_injection_checks() {
    let nullable = RuninatorType::Union(vec![RuninatorType::String, RuninatorType::Null]);
    let mut metadata = provider(
        ActionMetadata::new("run", "run")
            .with_parameters(vec![
                ParameterMetadata::optional("token", nullable.clone()).secret(),
                ParameterMetadata::optional("target", nullable),
            ])
            .with_authentication(ActionAuthenticationMetadata::required(vec![
                ActionAuthenticationAlternative::secrets(["token"]),
            ])),
    );
    metadata.actions[0].parameters[0]
        .credential_injections
        .push(CredentialInjection::Parameter {
            name: "target".into(),
            template: "${secret}".into(),
        });
    assert!(validate_provider_metadata(&metadata).is_ok());
    assert!(
        validate_action_authentication(
            &metadata.actions[0],
            &serde_json::json!({"token": "secret"}).into(),
            false
        )
        .is_ok()
    );
    assert!(
        validate_action_authentication(
            &metadata.actions[0],
            &serde_json::json!({"token": null}).into(),
            false
        )
        .is_err()
    );
    metadata.actions[0].parameters[1].ty =
        RuninatorType::Union(vec![RuninatorType::String, RuninatorType::Integer]);
    assert!(
        validate_provider_metadata(&metadata)
            .unwrap_err()
            .contains("not a declared string parameter")
    );
    metadata.actions[0].parameters[0]
        .credential_injections
        .clear();
    metadata.actions[0].parameters[0].ty = RuninatorType::Any;
    assert!(
        validate_provider_metadata(&metadata)
            .unwrap_err()
            .contains("non-secret string parameter")
    );
}
