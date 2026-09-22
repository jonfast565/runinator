#[allow(unused_imports)]
use super::*;

pub(super) struct CompletedPrompt {
    pub(super) result: String,
    pub(super) stop_reason: String,
    pub(super) usage: Value,
}
