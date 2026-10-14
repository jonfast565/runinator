//! Typed exports and invocation-scoped services for Runinator packages.
mod artifact_options;
mod context;
mod error_descriptor;
mod invocation_request;
mod process_request;
mod process_result;
mod provider_error;
mod registry;
pub use artifact_options::ArtifactOptions;
pub use context::Context;
pub use error_descriptor::ErrorDescriptor;
pub use invocation_request::InvocationRequest;
pub use process_request::ProcessRequest;
pub use process_result::ProcessResult;
pub use provider_error::ProviderError;
pub use registry::Registry;
pub const PROTOCOL_VERSION: u8 = 1;
pub type Result<T> = std::result::Result<T, ProviderError>;
