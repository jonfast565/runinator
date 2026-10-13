//! the `packages` provider: one action, `invoke`.

use runinator_platform::cancellation_token::CancellationToken;
use std::sync::Arc;

use runinator_models::packages::PACKAGES_INVOKE;
use runinator_models::packages::PACKAGES_PROVIDER;
use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionEvent;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};
use runinator_sandbox::{LineSink, Stream};

use crate::errors::INVALID_REQUEST;
use crate::request::InvocationRequest;
use crate::runtime::InvocationRuntime;

#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;

mod packages_provider;
pub use packages_provider::PackagesProvider;

mod event_sink;
use event_sink::EventSink;
mod invocation_control_guard;
use invocation_control_guard::InvocationControlGuard;
