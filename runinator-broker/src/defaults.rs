//! Shared defaults for native clients and direct broker adapters.
pub(crate) const DEFAULT_BACKEND: &str = "tcp";
pub(crate) const DEFAULT_ENDPOINT: &str = "127.0.0.1:7070";
pub(crate) const DEFAULT_CONTROL_TOPIC: &str = "runinator.control";
pub(crate) const DEFAULT_AGENT_TOPIC: &str = "runinator.agent";
pub(crate) const DEFAULT_EFFECT_TOPIC: &str = "runinator.effects";
pub(crate) const DEFAULT_INFRASTRUCTURE_EFFECT_TOPIC: &str = "runinator.effects.infrastructure";
pub(crate) const DEFAULT_EFFECT_RESULT_TOPIC: &str = "runinator.effect-results";
pub(crate) const DEFAULT_WAKE_TOPIC: &str = "runinator.wake";
pub(crate) const DEFAULT_INGRESS_TOPIC: &str = "runinator.ingress";
pub(crate) const DEFAULT_EVENT_TOPIC: &str = "runinator.events";
pub(crate) const DEFAULT_CLIENT_ID: &str = "runinator";
