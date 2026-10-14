use serde::Deserialize;
/// Captured output of a successful host-process call.
#[derive(Debug, Deserialize)]
pub struct ProcessResult {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}
