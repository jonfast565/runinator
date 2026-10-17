//! Stable identities and authored paths for durable Runinator artifacts.
//!
//! A path is a user-facing lookup handle. An [`ArtifactRef`] is the durable edge stored in another
//! artifact: it always carries the target UUID and may retain the authored path for diagnostics and
//! decompilation. Renaming or moving an artifact therefore changes a lookup mapping, not every
//! dependent definition.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The native durable artifact collections. This is deliberately not a polymorphic database
/// table; each kind remains owned by its existing table and lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    Workflow,
    Pipeline,
    CodePackage,
    Setting,
    ExecutionProfile,
}

#[cfg(test)]
#[path = "artifacts_tests.rs"]
mod tests;

mod artifact_path;
pub use artifact_path::ArtifactPath;

mod artifact_revision_pin;
pub use artifact_revision_pin::ArtifactRevisionPin;

mod artifact_ref;
pub use artifact_ref::ArtifactRef;

mod revision_selector;
pub use revision_selector::RevisionSelector;
