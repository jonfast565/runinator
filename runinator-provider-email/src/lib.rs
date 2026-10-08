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

use runinator_models::providers::ProviderMetadata;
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
        runinator_provider_metadata::email::metadata()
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
