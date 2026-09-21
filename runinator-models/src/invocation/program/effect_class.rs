use super::*;

/// how far a value can travel from where it is computed.
///
/// the ordering matters: a program's class is the strongest class of anything in it, so this is a
/// lattice with `Pure` at the bottom. `Unknown` is *not* the top — it is "cannot be decided
/// statically", which is why it is rejected in pure-only positions rather than being treated as
/// durable and dispatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectClass {
    /// no effect and no observation: same inputs, same answer, anywhere.
    Pure,
    /// observes the host but reaches nothing external — `now`, `UUID`, `env`.
    ///
    /// evaluated in the reducer and *recorded* in the continuation, so a replay, a debugger step,
    /// or a shadow cursor sees the value the real run saw rather than a fresh one.
    Local,
    /// reaches something outside the process, so it must become a durable, retryable call.
    Durable,
    /// a first-class function parameter whose effect depends on what gets passed. legal in a
    /// durable program, rejected where only pure code is allowed.
    Unknown,
}

impl EffectClass {
    /// the class of a program containing both.
    pub fn join(self, other: Self) -> Self {
        self.max(other)
    }

    /// whether this can be evaluated to completion inside the reducer.
    pub fn is_in_process(self) -> bool {
        matches!(self, Self::Pure | Self::Local)
    }
}
