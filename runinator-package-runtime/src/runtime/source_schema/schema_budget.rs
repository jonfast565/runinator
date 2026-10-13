use runinator_platform::cancellation_token::CancellationToken;
use std::time::{Duration, Instant};

pub(super) struct SchemaBudget<'a> {
    token: &'a CancellationToken,
    deadline: Instant,
}

impl<'a> SchemaBudget<'a> {
    pub(super) fn new(token: &'a CancellationToken) -> Self {
        Self {
            token,
            deadline: Instant::now() + Duration::from_secs(10),
        }
    }
    pub(super) fn check(&self) -> Result<(), String> {
        if self.token.is_cancelled() {
            return Err("schema regeneration canceled".into());
        }
        if Instant::now() >= self.deadline {
            return Err("schema regeneration exceeded ten seconds".into());
        }
        Ok(())
    }
}
