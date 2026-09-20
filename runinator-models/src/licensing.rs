//! Signed commercial-license claims and redacted runtime status.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const LICENSE_SETTINGS_SCOPE: &str = "server";
pub const LICENSE_INSTALLATION_ID_NAME: &str = "license_installation_id";
pub const LICENSE_TOKEN_NAME: &str = "license_token";

mod license_claims;
pub use license_claims::LicenseClaims;
mod license_limits;
pub use license_limits::LicenseLimits;
mod license_state;
pub use license_state::LicenseState;
mod license_status;
pub use license_status::LicenseStatus;
mod license_tier;
pub use license_tier::LicenseTier;
