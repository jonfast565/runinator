//! language-neutral package preparation and execution.

pub mod errors;
pub mod foreign_languages;
mod invocation_request;
pub mod languages;
mod runtime;

pub use invocation_request::{
    CONTEXT_KEY, HANDLER_KEY, INPUT_KEY, InvocationRequest, LIMITS_KEY, PACKAGE_PATH_KEY,
    RUNTIME_KEY,
};
pub use languages::{RuntimeAdapter, adapter_for, default_image, foreign_code_adapter};
pub use runtime::{
    DockerInvocationRuntime, HostInvocationRuntime, InvocationOutcome, InvocationRuntime,
    PackageInvocationRuntime,
};
mod host_process_request;
pub use host_process_request::HostProcessRequest;
pub use runtime::run_host_process;
mod source_digest;
pub use source_digest::source_digest;

mod preparation_observer;
pub use preparation_observer::{clear_preparation_observations, preparation_observations};
mod package_preparation;
pub use package_preparation::PackagePreparation;
pub use runtime::{
    describe_package, managed_python_executable, prepare_package, read_output_value,
};

mod foreign_invocation;
pub use foreign_invocation::ForeignInvocation;

mod package_describe_request;
pub use package_describe_request::PackageDescribeRequest;
pub use runtime::regenerate_package_schema;
