use runinator_models::packages::PackageExecutorObservation;
use std::sync::{Mutex, OnceLock};
static OBSERVATION: OnceLock<Mutex<Option<PackageExecutorObservation>>> = OnceLock::new();

pub fn executor_observation() -> Option<PackageExecutorObservation> {
    OBSERVATION
        .get_or_init(Default::default)
        .lock()
        .ok()
        .and_then(|value| value.clone())
}
pub fn clear_executor_observation() {
    if let Ok(mut value) = OBSERVATION.get_or_init(Default::default).lock() {
        *value = None;
    }
}
pub fn observe_executor(
    backend: &str,
    result: &Result<(), runinator_platform::errors::SendableError>,
) {
    if let Ok(mut value) = OBSERVATION.get_or_init(Default::default).lock() {
        *value = Some(PackageExecutorObservation {
            backend: backend.into(),
            ready: result.is_ok(),
            checked_at: chrono::Utc::now(),
            error_code: result
                .as_ref()
                .err()
                .map(|error| runinator_platform::errors::error_code_or_unknown(error.as_ref())),
            reason: result
                .as_ref()
                .err()
                .map(|error| error.to_string().chars().take(1024).collect()),
        });
    }
}
