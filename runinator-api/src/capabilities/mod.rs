//! Narrow API capabilities preserve authorization scope and API error classification.

mod package_artifacts;
pub use package_artifacts::PackageArtifactSource;
mod package_exports;
pub use package_exports::PackageExportResolver;
mod execution_policy;
pub use execution_policy::ExecutionPolicySource;
mod run_secrets;
pub use run_secrets::RunSecretReader;
mod run_files;
pub use run_files::RunFileSource;
mod execution_profiles;
pub use execution_profiles::ExecutionProfileSource;
mod artifact_content;
pub use artifact_content::ArtifactContentUploader;
mod workspace_objects;
pub use workspace_objects::WorkspaceObjectTransport;
mod workspace_checkouts;
pub use workspace_checkouts::WorkspaceCheckoutClient;

mod capability_error;
pub use capability_error::CapabilityError;
mod capability_error_kind;
pub use capability_error_kind::CapabilityErrorKind;
pub type CapabilityResult<T> = std::result::Result<T, CapabilityError>;
mod idempotency;
pub use idempotency::IdempotencyClient;

#[cfg(test)]
mod capability_error_tests;
