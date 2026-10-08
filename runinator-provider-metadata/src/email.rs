#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "email".into(),
        actions: vec![
            ActionMetadata::new("send", "Send an email via SMTP")
                .with_parameters(vec![
                    ParameterMetadata::required("to", RuninatorType::String),
                    ParameterMetadata::optional("from", RuninatorType::String),
                    ParameterMetadata::required("subject", RuninatorType::String),
                    ParameterMetadata::optional("body", RuninatorType::String),
                    ParameterMetadata::optional("html_body", RuninatorType::String),
                    ParameterMetadata::optional("smtp_host", RuninatorType::String),
                    ParameterMetadata::optional("smtp_port", RuninatorType::Integer),
                    ParameterMetadata::optional("smtp_user", RuninatorType::String),
                    ParameterMetadata::optional("smtp_password", RuninatorType::String).secret(),
                ])
                .with_results(vec![
                    ResultMetadata::new("sent", RuninatorType::Boolean),
                    ResultMetadata::new(
                        "notification_id",
                        RuninatorType::Union(vec![RuninatorType::String, RuninatorType::Null]),
                    ),
                    ResultMetadata::new("recipient", RuninatorType::String),
                ])
                .with_authentication(ActionAuthenticationMetadata::optional(vec![
                    ActionAuthenticationAlternative::secrets(["smtp_password"]),
                ])),
            ActionMetadata::new(
                "notify",
                "Post an in-app notification visible in Command Center",
            )
            .with_parameters(vec![
                ParameterMetadata::required("title", RuninatorType::String),
                ParameterMetadata::optional("body", RuninatorType::String),
                ParameterMetadata::optional("severity", RuninatorType::String),
                ParameterMetadata::optional("target", RuninatorType::String),
                ParameterMetadata::optional("metadata", RuninatorType::map(RuninatorType::Any)),
            ])
            .with_results(vec![
                ResultMetadata::new("notification_id", RuninatorType::String),
                ResultMetadata::new("title", RuninatorType::String),
            ]),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    }
}
