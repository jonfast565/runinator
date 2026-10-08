//! Provider-agnostic, file-backed execution identities.
//!
//! Profiles describe how an enrolled desktop agent collects credential material and how a worker
//! exposes one immutable publication to a provider effect. Blob locations and plaintext bytes are
//! deliberately absent from every public shape in this module.

use runinator_platform::validation::is_portable_environment_name;
use std::collections::BTreeMap;
use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::artifacts::{ArtifactKind, ArtifactPath, ArtifactRef};
use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::bounded_text;
use runinator_platform::validation::required_text;

mod execution_profile_source;
pub use self::execution_profile_source::ExecutionProfileSource;

fn default_glob() -> String {
    "*".into()
}

const fn default_spec_version() -> u32 {
    1
}

mod execution_profile_health;
pub use self::execution_profile_health::ExecutionProfileHealth;

mod execution_profile_approval_state;
pub use self::execution_profile_approval_state::ExecutionProfileApprovalState;

mod execution_profile_operation_kind;
pub use self::execution_profile_operation_kind::ExecutionProfileOperationKind;

mod execution_profile_operation_state;
pub use self::execution_profile_operation_state::ExecutionProfileOperationState;

const fn default_true() -> bool {
    true
}

fn validate_profile_command(
    path: &str,
    command: &ExecutionProfileCommand,
) -> Result<(), ValidationError> {
    if command.argv.is_empty() || command.argv.iter().any(|value| value.trim().is_empty()) {
        return Err(ValidationError::new(
            format!("{path}.argv"),
            "must contain only non-blank arguments",
        ));
    }
    let mut environment_names = HashSet::new();
    for (name, value) in &command.environment {
        if !is_portable_environment_name(name.trim()) {
            return Err(ValidationError::new(
                format!("{path}.environment.{name}"),
                "is not a portable environment variable name",
            ));
        }
        if !environment_names.insert(name.trim().to_ascii_lowercase()) {
            return Err(ValidationError::new(
                format!("{path}.environment.{name}"),
                "duplicates another name ignoring case",
            ));
        }
        if value.contains('\0') {
            return Err(ValidationError::new(
                format!("{path}.environment.{name}"),
                "cannot contain a null byte",
            ));
        }
    }
    Ok(())
}

pub fn validate_environment_template(value: &str) -> Result<(), String> {
    if value.starts_with('/')
        || value.as_bytes().get(1) == Some(&b':')
        || value.contains("../")
        || value.ends_with("/..")
    {
        return Err(
            "environment paths must be rooted with ${PROFILE_ROOT} or ${PROFILE_HOME}".into(),
        );
    }
    let remainder = value
        .replace("${PROFILE_ROOT}", "")
        .replace("${PROFILE_HOME}", "");
    if remainder.contains("${") {
        return Err(
            "environment values may reference only ${PROFILE_ROOT} and ${PROFILE_HOME}".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "execution_profiles_tests.rs"]
mod tests;

mod execution_profile_command;
pub use execution_profile_command::ExecutionProfileCommand;

mod execution_profile_collection_spec;
pub use execution_profile_collection_spec::ExecutionProfileCollectionSpec;

mod execution_profile_exposure_spec;
pub use execution_profile_exposure_spec::ExecutionProfileExposureSpec;

mod execution_profile;
pub use execution_profile::ExecutionProfile;

mod execution_profile_operation;
pub use execution_profile_operation::ExecutionProfileOperation;

mod execution_profile_agent_status;
pub use execution_profile_agent_status::ExecutionProfileAgentStatus;

mod execution_profile_collection_status;
pub use execution_profile_collection_status::ExecutionProfileCollectionStatus;

mod execution_profile_agent_status_request;
pub use execution_profile_agent_status_request::ExecutionProfileAgentStatusRequest;

mod execution_profile_operation_claim_request;
pub use execution_profile_operation_claim_request::ExecutionProfileOperationClaimRequest;

mod execution_profile_operation_complete_request;
pub use execution_profile_operation_complete_request::ExecutionProfileOperationCompleteRequest;

mod execution_profile_revision;
pub use execution_profile_revision::ExecutionProfileRevision;

mod execution_profile_binding;
pub use execution_profile_binding::ExecutionProfileBinding;

mod materialized_execution_profile;
pub use materialized_execution_profile::MaterializedExecutionProfile;

mod execution_profile_put_request;
pub use execution_profile_put_request::ExecutionProfilePutRequest;

mod execution_profile_publish_request;
pub use execution_profile_publish_request::ExecutionProfilePublishRequest;

mod execution_profile_status_request;
pub use execution_profile_status_request::ExecutionProfileStatusRequest;
