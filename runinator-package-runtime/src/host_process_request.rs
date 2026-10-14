use runinator_platform::cancellation_token::CancellationToken;
use runinator_sandbox::LineSink;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

/// invocation-scoped request to the shared native process service.
pub struct HostProcessRequest {
    pub inherit_environment: bool,
    pub argv: Vec<String>,
    pub working_directory: Option<PathBuf>,
    pub environment: BTreeMap<String, String>,
    pub remove_environment: Vec<String>,
    pub timeout: Duration,
    pub cancellation: CancellationToken,
    pub logs: Option<Arc<dyn LineSink>>,
}
