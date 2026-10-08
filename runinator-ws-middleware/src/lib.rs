//! the request-gating layers that sit between the http surface and every handler crate:
//! authentication, authorization, per-principal rate limiting, and global overload protection.
//!
//! it depends on `runinator-ws-core` for the json error envelope it replies with, and on nothing
//! that registers a route — `runinator-ws` applies these layers when it assembles the router.

pub mod auth;
pub mod authz;
pub mod circuit_breaker;
pub mod errors;
pub mod overload;
pub mod rate_limit;

pub use auth::{AuthConfig, AuthOptions, AuthState, auth_middleware};
mod product_boundary;
pub use product_boundary::product_boundary_middleware;
mod capability_guard;
pub use capability_guard::{CapabilityGuardState, capability_guard_middleware};
mod license_limits;
pub use license_limits::{LicenseLimitState, license_limit_middleware};
mod runtime_policy;
pub use circuit_breaker::{
    CircuitBreakerConfig, CircuitBreakerRejection, circuit_breaker_middleware,
};
pub use overload::{OverloadConfig, apply_overload_protection};
pub use rate_limit::{RateLimitConfig, RateLimiter, rate_limit_middleware};
pub use runtime_policy::{RuntimePolicy, RuntimePolicySnapshot};

pub mod managed_run_override;
