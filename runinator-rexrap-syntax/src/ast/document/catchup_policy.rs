/// what a cron trigger does with slots that came due while nothing was firing them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CatchupPolicy {
    /// collapse the backlog into a single run. the runtime default.
    #[default]
    FireOnce,
    /// replay each missed slot as its own run, up to `max`.
    FireAll,
    /// abandon slots later than `grace` and re-anchor to the next future one.
    Skip,
}

impl CatchupPolicy {
    /// the keyword this policy renders as, which is also its runtime name.
    pub fn keyword(self) -> &'static str {
        match self {
            CatchupPolicy::FireOnce => "fire_once",
            CatchupPolicy::FireAll => "fire_all",
            CatchupPolicy::Skip => "skip",
        }
    }
}
