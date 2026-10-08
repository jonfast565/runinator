//! Deployment policy captured when a workspace checkout or import is admitted.

use crate::errors::WORKSPACE_INVALID;
use crate::errors::WORKSPACE_LIMIT;
use runinator_platform::errors::SendableError;
use serde::{Deserialize, Serialize};

#[path = "workspace_limits/workspace_limits.rs"]
mod workspace_limits;
pub use workspace_limits::WorkspaceLimits;

#[path = "workspace_limits/workspace_usage.rs"]
mod workspace_usage;
pub use workspace_usage::WorkspaceUsage;
