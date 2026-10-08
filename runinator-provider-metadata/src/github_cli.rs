#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "github_cli".into(),
        actions: vec![
            ActionMetadata::new("api", "Call a GitHub REST endpoint through gh")
                .with_parameters(vec![
                    ParameterMetadata::required("endpoint", RuninatorType::String),
                    ParameterMetadata::optional("method", RuninatorType::String)
                        .with_default(json!("GET")),
                    ParameterMetadata::optional("body", RuninatorType::Any),
                    ParameterMetadata::optional(
                        "headers",
                        RuninatorType::map(RuninatorType::String),
                    ),
                    ParameterMetadata::optional("hostname", RuninatorType::String),
                    ParameterMetadata::optional("paginate", RuninatorType::Boolean)
                        .with_default(json!(false)),
                ])
                .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)])
                .with_delivery_semantics(DeliverySemantics::AtLeastOnce),
            ActionMetadata::new("graphql", "Call the GitHub GraphQL API through gh")
                .with_parameters(vec![
                    ParameterMetadata::required("query", RuninatorType::String),
                    ParameterMetadata::optional(
                        "variables",
                        RuninatorType::map(RuninatorType::Any),
                    ),
                    ParameterMetadata::optional("hostname", RuninatorType::String),
                ])
                .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)])
                .with_delivery_semantics(DeliverySemantics::AtLeastOnce),
            ActionMetadata::new("run", "Run an allowlisted GitHub CLI command")
                .with_parameters(vec![ParameterMetadata::required(
                    "args",
                    RuninatorType::array(RuninatorType::String),
                )])
                .with_results(vec![
                    ResultMetadata::new("stdout", RuninatorType::String),
                    ResultMetadata::new("stderr", RuninatorType::String),
                ]),
        ]
        .into_iter()
        .map(with_github_cli_authentication)
        .collect(),
        metadata: ProviderRuntimeMetadata {
            credential_scopes: vec!["github".into()],
            contract: None,
            execution_profile: ExecutionProfileSupport::Subprocess,
        },
    }
}

fn with_github_cli_authentication(mut action: ActionMetadata) -> ActionMetadata {
    action.parameters.push(
        ParameterMetadata::optional("token", RuninatorType::String)
            .secret()
            .inject(CredentialInjection::Environment {
                name: "GH_TOKEN".into(),
                template: "${secret}".into(),
            }),
    );
    action.authentication = Some(ActionAuthenticationMetadata::required(vec![
        ActionAuthenticationAlternative::secrets(["token"]),
        ActionAuthenticationAlternative::ExecutionProfile,
        ActionAuthenticationAlternative::LocalMachine,
    ]));
    action
}
