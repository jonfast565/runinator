//! the `functions` provider: one action, `invoke`.

use runinator_platform::cancellation_token::CancellationToken;
use std::sync::Arc;

use runinator_models::functions::FUNCTIONS_INVOKE;
use runinator_models::functions::FUNCTIONS_PROVIDER;
use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionEvent;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};
use runinator_sandbox::{LineSink, Stream};

use crate::errors::INVALID_REQUEST;
use crate::request::InvocationRequest;
use crate::runtime::{DockerInvocationRuntime, InvocationRuntime};

/// executes packaged functions staged by the worker.

// bridges the sandbox's line sink onto the worker's chunk events.

#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;

mod functions_provider;
pub use functions_provider::FunctionsProvider;

mod event_sink;
use event_sink::EventSink;
