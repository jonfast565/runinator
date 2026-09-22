#[allow(unused_imports)]
use super::*;

#[derive(Debug)]
pub(super) struct ExecResult {
    pub(super) result: String,
    pub(super) session_id: Option<String>,
    pub(super) usage: Value,
}
