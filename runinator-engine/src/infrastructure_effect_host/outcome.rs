use super::*;

/// What the host should do with one infrastructure effect delivery.
pub(super) enum Outcome {
    /// Publish this result on the effect-result channel now.
    Settle(EffectResult),
    /// Nothing to publish. The durable effect receipt is the registration for an external
    /// interaction or coordinator, and its owning adapter settles that effect id later.
    Registered,
    /// The effect completes at a known future instant. Arm a timer wake carrying the result the
    /// host would have returned, rather than holding a task open for the whole wait: the waker
    /// sleeps on it and hands the result back through the ingress channel once due.
    Timer {
        due_at: DateTime<Utc>,
        result: EffectResult,
    },
}
