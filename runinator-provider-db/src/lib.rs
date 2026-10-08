//! a generic SQL database provider: sqlite, postgres, and mariadb behind one action surface.
//! statements are the primitive — rows come back typed, non-queries come back as counts, and
//! spreadsheet export is an option on a query rather than the reason to run one.

mod actions;
mod connector;
mod engine;
mod errors;
mod export;
mod helpers;
mod rowset;
mod statement;

use std::sync::Arc;

use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

#[derive(Clone)]
pub struct DbProvider;

/// the engine selector shared by every action.

/// the connection string, always secret so authors reference it as `secret.*` and the worker
/// resolves it late.

impl Provider for DbProvider {
    fn name(&self) -> String {
        "db".to_string()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::db::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let parameters = request.parameters.into();
        let timeout = request.timeout_secs;

        match request.action_function.as_str() {
            "query" => actions::query::run(parameters, timeout, token),
            "execute" => actions::execute::run(parameters, timeout, token),
            "script" => actions::script::run(parameters, timeout, token),
            "provision" => actions::provision::run(parameters, timeout, token),
            "inspect" => actions::inspect::run(parameters, timeout, token),
            _ => Err(errors::UNSUPPORTED_CALL.error(format!(
                "Unsupported database provider call '{}'",
                request.action_function
            ))),
        }
    }
}

#[cfg(test)]
mod lib_tests;

#[allow(unused_imports)]
pub(crate) use runinator_provider_metadata::db::{
    column_type, connection_parameter, engine_parameter, execute_action, export_parameter,
    export_result_type, inspect_action, provision_action, query_action, script_action,
    shape_parameter, statement_parameters,
};
