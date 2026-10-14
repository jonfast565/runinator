//! shared helpers for runinator provider crates.

pub mod process_events;
pub mod terminal;

pub use runinator_models::runs::ProviderExecutionRequest;
use runinator_platform::errors::SendableError;
pub use serde::de::DeserializeOwned;

use runinator_platform::errors::ErrorDescriptor;
use std::process::Command;

/// Apply a materialized execution profile at the provider's chosen point in command construction.
/// Explicit environment entries override `home`; providers then apply credential injections.
pub fn apply_execution_profile(
    command: &mut Command,
    profile: Option<&runinator_models::execution_profiles::MaterializedExecutionProfile>,
) {
    let Some(profile) = profile else {
        return;
    };
    if let Some(home) = &profile.home {
        command.env("HOME", home);
    }
    command.envs(&profile.environment);
}

/// Apply worker-materialized environment and argument credentials at the provider's chosen point
/// in command construction. Values are deliberately never formatted into diagnostics.
pub fn apply_command_credentials(command: &mut Command, request: &ProviderExecutionRequest) {
    command.envs(&request.credential_injections.environment);
    command.args(&request.credential_injections.arguments);
}

/// Apply worker-materialized credential headers to a blocking HTTP request.
pub fn apply_blocking_http_credentials(
    mut builder: reqwest::blocking::RequestBuilder,
    request: &ProviderExecutionRequest,
) -> Result<reqwest::blocking::RequestBuilder, SendableError> {
    for (name, value) in &request.credential_injections.headers {
        builder = builder.header(name, value);
    }
    Ok(builder)
}

pub use runinator_platform::filesystem::resolve_working_dir;

/// deserialize a provider request's parameters into `T`, tagging failures with the
/// caller's invalid-params error descriptor so each provider keeps its own error code.
pub fn parse_params<T: DeserializeOwned>(
    request: &ProviderExecutionRequest,
    invalid: &ErrorDescriptor,
) -> Result<T, SendableError> {
    serde_json::from_value(request.parameters.clone().into()).map_err(|e| invalid.error(e))
}

/// generate a crate-local generic `parse_params(request)` that delegates to
/// [`parse_params`] with the given invalid-params descriptor path. Lets providers keep
/// their existing call sites while sharing the deserialization logic.
#[macro_export]
macro_rules! provider_parse_params {
    ($invalid:path) => {
        pub(crate) fn parse_params<T: $crate::DeserializeOwned>(
            request: &$crate::ProviderExecutionRequest,
        ) -> ::core::result::Result<T, ::runinator_platform::errors::SendableError> {
            $crate::parse_params(request, &$invalid)
        }
    };
}

#[cfg(test)]
mod lib_tests;
