//! Email + in-app notification provider.
//!
//! Exposes two actions:
//!   - `email.send`: SMTP delivery via lettre, with credentials read from
//!     the `target_url` (RUNINATOR_HOME-relative is not used; SMTP config
//!     comes via parameters or env: SMTP_HOST/SMTP_PORT/SMTP_USER/SMTP_PASSWORD).
//!   - `notification.send`: Posts a row to `/notifications` on the WS service.
//!     Use this for in-app notifications visible in the Command Center.
//!
//! Both actions persist a `notifications` row when a service URL is reachable
//! (via env var RUNINATOR_SERVICE_URL, seeded by the worker from its API URL).

mod errors;
mod params;
mod send;

use std::sync::Arc;

use runinator_models::providers::ActionAuthenticationAlternative;
use runinator_models::providers::ActionAuthenticationMetadata;
use runinator_models::providers::ActionMetadata;
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::ProviderRuntimeMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use send::{send_email, send_notification};

#[derive(Clone)]
pub struct EmailProvider;

impl Provider for EmailProvider {
    fn name(&self) -> String {
        "email".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            name: self.name(),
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
                        ParameterMetadata::optional("smtp_password", RuninatorType::String)
                            .secret(),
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

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| errors::RUNTIME.error(err))?;
        runtime.block_on(async move {
            match request.action_function.as_str() {
                "send" => send_email(&request).await,
                "notify" => send_notification(&request).await,
                other => Err(errors::UNKNOWN_ACTION.error(other)),
            }
        })
    }
}
