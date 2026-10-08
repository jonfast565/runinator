//! Offline commercial-license verification and entitlement evaluation.

use runinator_models::licensing::LicenseTier;

pub mod errors;
mod license_verifier;

pub use license_verifier::LicenseVerifier;

pub fn tier_authorizes(tier: LicenseTier, required: LicenseTier) -> bool {
    tier >= required
}
