//! code packages: immutable code published to the platform and invoked as ordinary actions.
//!
//! the shape is four nested things plus two references:
//!
//! ```text
//! CodePackage          "image-tools", owned by an org
//!   └── PackageVersion    version 3, pinned to one artifact digest, immutable once published
//!         └── PackageExport   "resize", with typed input and output
//!   └── PackageAlias      "production" -> version 3, the one movable pointer
//! PackageArtifact         the bytes, addressed by their sha-256
//! PackageBinding          what a compiled workflow records so it keeps calling version 3
//! ```
//!
//! an alias points at a *version*, not an export, so every export in a package advances together —
//! a package is released as a unit, and a per-export alias would let two exports of one deploy
//! disagree about which code they are.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::providers::{ActionMetadata, ParameterMetadata, ResultMetadata};
use crate::value::Value;
use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::optional_text;
use runinator_platform::validation::required_text;

mod package_preparation_observation;
mod package_preparation_state;
mod package_worker_preparation;
pub use package_preparation_observation::PackagePreparationObservation;
pub use package_preparation_state::PackagePreparationState;
pub use package_worker_preparation::PackageWorkerPreparation;

mod alias;
mod artifact;
mod binding;
mod export;
mod package;
mod version;

pub use alias::PackageAlias;
pub use artifact::{ARTIFACT_MEDIA_TYPE, DIGEST_PREFIX, PackageArtifact};
pub use binding::PackageBinding;
pub use export::{
    PackageExecutionMode, PackageExport, PackageExportImplementation, PackageResourceLimits,
    PackageRuntimeSpec, PackageSdkSpec,
};
mod package_execution_policy;
pub use package::CodePackage;
pub use package_execution_policy::PackageExecutionPolicy;
pub use version::PackageVersion;

/// the alias every package has unless an operator makes another. named rather than implied so the
/// CLI, the UI, and the invocation API all resolve the same default.
pub const DEFAULT_ALIAS: &str = "latest";

/// A version number reserved for a package that is being published by the same pack currently
/// compiling a workflow.
///
/// A compiled pack cannot know the database UUIDs or the monotonic version number that publish
/// will assign. The client therefore binds calls to deterministic *temporary* UUIDs and this
/// reserved version. The pack importer replaces those bindings with the newly published catalog
/// entries before it persists the workflow. Store implementations must never assign this value to
/// a real release.
pub const PROVISIONAL_PACKAGE_VERSION: i64 = i64::MAX;

/// the provider name a packaged function call lowers to. per-package authoring names
/// (`packages.image_tools`) are catalog entries; this is the one provider a worker resolves.
pub const PACKAGES_PROVIDER: &str = "packages";

/// the single action that provider advertises. the worker validates an action's function against
/// provider metadata before executing, so per-export names would be rejected — the export is named
/// by the binding instead.
pub const PACKAGES_INVOKE: &str = "invoke";

/// the prefix a per-package authoring provider carries in the catalog, e.g. `packages.image_tools`.
pub const PACKAGES_NAMESPACE_PREFIX: &str = "packages.";

fn packaged_provider_name(namespace: Option<&str>, package_name: &str) -> String {
    match namespace {
        Some(namespace) => format!("{PACKAGES_NAMESPACE_PREFIX}{namespace}.{package_name}"),
        None => format!("{PACKAGES_NAMESPACE_PREFIX}{package_name}"),
    }
}

/// the routing label a worker must advertise to run code packages. execution needs a container
/// runtime, which not every worker has, so an unlabelled pool must not receive these actions.
pub const PACKAGES_RUNNER_LABEL: &str = "packages";

/// the parameter names the worker injects for one invocation.
///
/// they live here rather than in the provider crate because two other places need them: the
/// provider advertises them, and the engine writes the same metadata into the catalog when a
/// package is published — publishing must not depend on a worker having started, which is the whole
/// point of a durable catalog. one definition, so the two cannot disagree.
pub const INVOKE_PACKAGE_PATH: &str = "package_path";
pub const INVOKE_HANDLER: &str = "handler";
pub const INVOKE_RUNTIME: &str = "runtime";
pub const INVOKE_LIMITS: &str = "limits";
pub const INVOKE_INPUT: &str = "input";
pub const INVOKE_CONTEXT: &str = "context";
pub const INVOKE_METADATA: &str = "callable_metadata";
pub const INVOKE_PROVIDER_METADATA: &str = "provider_metadata";
pub const INVOKE_IMPLEMENTATION: &str = "implementation";
pub const INVOKE_EXECUTION_POLICY: &str = "execution_policy";

/// the metadata for the one action the `packages` provider advertises.
pub fn invoke_action_metadata() -> ActionMetadata {
    use crate::types::RuninatorType;
    ActionMetadata::new(PACKAGES_INVOKE, "invoke a published code-package export").with_parameters(
        vec![
            // required of the *worker*, not of the author: staging fills these in before the provider
            // runs, so they are optional here — a compiled action carries only `input`, and validation
            // sees the action exactly as it was compiled.
            ParameterMetadata::optional(INVOKE_PACKAGE_PATH, RuninatorType::String),
            ParameterMetadata::optional(INVOKE_HANDLER, RuninatorType::String),
            ParameterMetadata::optional(INVOKE_RUNTIME, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_LIMITS, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_INPUT, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_CONTEXT, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_METADATA, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_PROVIDER_METADATA, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_IMPLEMENTATION, RuninatorType::Any),
            ParameterMetadata::optional(INVOKE_EXECUTION_POLICY, RuninatorType::Any),
        ],
    )
}

/// the provider metadata for the runtime `packages` provider.
pub fn packages_provider_metadata() -> crate::providers::ProviderMetadata {
    crate::providers::ProviderMetadata {
        name: PACKAGES_PROVIDER.to_string(),
        actions: vec![invoke_action_metadata()],
        metadata: Default::default(),
    }
}

/// how a caller named the version it wants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageVersionRef {
    /// an alias, resolved at call time — so it follows a promotion.
    Alias(String),
    /// an exact version number, which no promotion moves.
    Exact(i64),
}

impl Default for PackageVersionRef {
    fn default() -> Self {
        PackageVersionRef::Alias(DEFAULT_ALIAS.to_string())
    }
}

#[cfg(test)]
#[path = "packages_tests.rs"]
mod tests;

mod package_catalog_entry;
pub use package_catalog_entry::PackageCatalogEntry;

mod package_detail;
pub use package_detail::PackageDetail;

mod new_package_version;
pub use new_package_version::NewPackageVersion;

mod new_package;
pub use new_package::NewPackage;

mod new_package_export;
pub use new_package_export::NewPackageExport;

mod package_invocation_target;
pub use package_invocation_target::PackageInvocationTarget;

mod package_adapter_workflow;
pub use package_adapter_workflow::PackageAdapterWorkflow;

/// Split a package lookup name at its final namespace separator.
pub fn split_qualified_package_name(package: &str) -> (Option<String>, String) {
    match package.rsplit_once('.') {
        Some((namespace, name)) => (Some(namespace.to_string()), name.to_string()),
        None => (None, package.to_string()),
    }
}

/// Read an optional provider contract without discarding malformed declared metadata.
pub fn provider_metadata(
    manifest: &crate::value::Value,
) -> Result<Option<crate::providers::ProviderMetadata>, ValidationError> {
    let Some(value) = manifest
        .get("provider")
        .filter(|value| !matches!(value, Value::Null))
    else {
        return Ok(None);
    };
    let provider: crate::providers::ProviderMetadata = value
        .decode()
        .map_err(|error| ValidationError::new("manifest.provider", error.to_string()))?;
    provider
        .validate()
        .map_err(|error| ValidationError::new("manifest.provider", error.to_string()))?;
    Ok(Some(provider))
}

/// Resolve the full export contract used for typing and worker parameter/result validation.
/// An explicit provider must declare exactly one matching effectful action; only packages without
/// provider metadata derive a generic export contract.
pub fn export_action_metadata(
    provider: Option<&crate::providers::ProviderMetadata>,
    name: &str,
    description: Option<&str>,
    input: &[ParameterMetadata],
    output: &[ResultMetadata],
) -> Result<ActionMetadata, ValidationError> {
    if let Some(provider) = provider {
        provider.validate()?;
        let mut actions = provider
            .actions
            .iter()
            .filter(|action| action.function_name == name);
        let action = actions.next().ok_or_else(|| {
            ValidationError::new(
                "provider.actions",
                format!(
                    "provider '{}' does not declare export '{name}'",
                    provider.name
                ),
            )
        })?;
        if actions.next().is_some()
            || action.pure
            || action.parameters != input
            || action.results != output
        {
            return Err(ValidationError::new(
                "provider.actions",
                format!(
                    "provider '{}.{name}' must match the effectful export schema exactly once",
                    provider.name
                ),
            ));
        }
        return Ok(action.clone());
    }
    let mut action = ActionMetadata::new(name, description.unwrap_or("code package export"));
    action.parameters = input.to_vec();
    action.results = output.to_vec();
    Ok(action)
}

/// Validate one segment of a package, export, namespace, or alias call path.
pub fn validate_package_identifier(path: &str, value: &str) -> Result<(), ValidationError> {
    required_text(path, value, 64)?;
    if !value
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic())
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return Err(ValidationError::new(
            path,
            "must start with a letter and contain only letters, numbers, '_', and '-'",
        ));
    }
    Ok(())
}

/// A namespace is a bounded dotted sequence of addressable call-path segments.
pub fn validate_package_namespace(path: &str, value: &str) -> Result<(), ValidationError> {
    required_text(path, value, 255)?;
    for segment in value.split('.') {
        validate_package_identifier(path, segment)?;
    }
    Ok(())
}

/// Provider action contracts must cover every export exactly once.
pub fn validate_provider_exports(
    provider: &crate::providers::ProviderMetadata,
    exports: &[NewPackageExport],
) -> Result<(), ValidationError> {
    provider.validate()?;
    let mut names = std::collections::BTreeSet::new();
    if provider.actions.len() != exports.len()
        || provider.actions.iter().any(|action| {
            !names.insert(&action.function_name)
                || action.pure
                || !exports.iter().any(|export| {
                    export.name == action.function_name
                        && export.input == action.parameters
                        && export.output == action.results
                })
        })
    {
        return Err(ValidationError::new(
            "manifest.provider",
            "actions must match every effectful export and its schema exactly once",
        ));
    }
    Ok(())
}

mod package_schema_request;
pub use package_schema_request::PackageSchemaRequest;
mod package_schema_result;
pub use package_schema_result::PackageSchemaResult;

mod package_executor_observation;
pub use package_executor_observation::PackageExecutorObservation;
