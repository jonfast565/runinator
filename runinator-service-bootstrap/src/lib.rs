//! Composable infrastructure startup for Runinator service executables.
//!
//! This crate owns only shared process resources. Service runtimes, replica registration, and
//! route assembly remain in their domain crates.

pub use runinator_broker::{BrokerBuildError, BrokerClientConfig, BrokerConsumerProfile};
pub use runinator_db_cli;

/// Dispatch a resolved [`DatabaseResource`] to the concrete database selected by the service CLI.
#[macro_export]
macro_rules! dispatch_server_database {
    ($resource:expr, |$db:ident| $body:block) => {{
        let __resource = &$resource;
        $crate::runinator_db_cli::dispatch_database!(
            __resource.backend(),
            sqlite: __resource.sqlite_connection().to_string(),
            url: __resource.url().to_string(),
            |$db| $body
        )
    }};
}

mod blob_request;
pub use blob_request::BlobRequest;

mod database_request;
pub use database_request::DatabaseRequest;

mod database_resource;
pub use database_resource::DatabaseResource;

mod server_resources;
pub use server_resources::ServerResources;

mod server_resources_builder;
pub use server_resources_builder::ServerResourcesBuilder;

mod server_bootstrap_error;
pub use server_bootstrap_error::ServerBootstrapError;

#[cfg(feature = "cli")]
mod workspace_limits_args;
#[cfg(feature = "cli")]
pub use workspace_limits_args::WorkspaceLimitsArgs;
