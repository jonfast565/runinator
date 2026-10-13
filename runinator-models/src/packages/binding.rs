//! what a compiled workflow records so a promotion never changes what it calls.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::PROVISIONAL_PACKAGE_VERSION;

mod package_binding;
pub use package_binding::PackageBinding;
