use crate::InvocationRequest;
use chrono::Utc;
use runinator_models::packages::{
    PackageBinding, PackagePreparationObservation, PackagePreparationState,
};
use runinator_platform::{
    cancellation_token::CancellationToken,
    errors::{SendableError, extract_error_code},
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

const MAX_OBSERVATIONS: usize = 128;
type Observations = BTreeMap<String, (PackagePreparationObservation, PathBuf, u64)>;
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
static OBSERVATIONS: OnceLock<Mutex<Observations>> = OnceLock::new();
fn observations() -> &'static Mutex<Observations> {
    OBSERVATIONS.get_or_init(Mutex::default)
}

/// Snapshot for a worker heartbeat; never exposes local cache paths or build output.
pub fn preparation_observations() -> Vec<PackagePreparationObservation> {
    let mut records = observations()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    for (record, directory, _) in records.values_mut() {
        if record.state == PackagePreparationState::Ready && !directory.join(".ready").is_file() {
            record.state = PackagePreparationState::Evicted;
            record.updated_at = Utc::now();
        }
    }
    records
        .values()
        .map(|(record, _, _)| record.clone())
        .collect()
}

pub(crate) struct PreparationObserver {
    key: String,
    started: Instant,
    token: CancellationToken,
    deadline: Instant,
    finished: bool,
    shared_build: bool,
    generation: u64,
}
impl PreparationObserver {
    pub fn start(
        request: &InvocationRequest,
        cache_identity: &str,
        directory: PathBuf,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Option<Self> {
        let binding = request
            .context
            .get("package_binding")?
            .decode::<PackageBinding>()
            .ok()?;
        let key = format!(
            "{}:{}:{cache_identity}",
            binding.version_id, binding.export_id
        );
        let now = Utc::now();
        let record = PackagePreparationObservation {
            binding,
            cache_identity: cache_identity.into(),
            state: PackagePreparationState::Preparing,
            started_at: now,
            updated_at: now,
            duration_millis: 0,
            cache_hit: false,
            error_code: None,
            error_summary: None,
        };
        let mut records = observations()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if cache_identity.is_empty()
            && records.values().any(|(existing, _, _)| {
                existing.binding.version_id == record.binding.version_id
                    && existing.binding.export_id == record.binding.export_id
                    && existing.state == PackagePreparationState::Preparing
            })
        {
            return None;
        }
        if !cache_identity.is_empty() {
            records.remove(&format!(
                "{}:{}:",
                record.binding.version_id, record.binding.export_id
            ));
        }
        let shared_build = records
            .get(&key)
            .is_some_and(|(record, _, _)| record.state == PackagePreparationState::Preparing);
        if !shared_build {
            insert_record(&mut records, key.clone(), record, directory);
        }
        let generation = records.get(&key)?.2;
        Some(Self {
            key,
            started: Instant::now(),
            token: token.clone(),
            deadline,
            finished: false,
            shared_build,
            generation,
        })
    }
    pub fn building(&mut self) {
        self.shared_build = false;
        let mut records = observations()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((record, _, generation)) = records.get_mut(&self.key) {
            *generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            self.generation = *generation;
            self.started = Instant::now();
            record.started_at = Utc::now();
            record.updated_at = record.started_at;
            record.state = PackagePreparationState::Preparing;
            record.error_code = None;
            record.error_summary = None;
        }
    }
    pub fn ready(&mut self, cache_hit: bool) {
        self.finish(PackagePreparationState::Ready, cache_hit, None);
    }
    pub fn failed(&mut self, error: &SendableError) {
        let code = extract_error_code(error.as_ref()).filter(|code| {
            crate::errors::DICTIONARY
                .iter()
                .chain(runinator_platform::errors::DICTIONARY.iter())
                .any(|descriptor| descriptor.code == code)
        });
        let canceled = self.token.is_cancelled()
            || code.as_deref() == Some(crate::errors::INVOCATION_CANCELED.code);
        self.finish(
            if canceled {
                PackagePreparationState::Canceled
            } else {
                PackagePreparationState::Failed
            },
            false,
            code,
        );
    }
    fn finish(
        &mut self,
        state: PackagePreparationState,
        cache_hit: bool,
        error_code: Option<String>,
    ) {
        let mut records = observations()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((record, _, generation)) = records.get_mut(&self.key) {
            // a canceled waiter must not overwrite another caller's successfully prepared cache.
            if *generation == self.generation
                && (!self.shared_build || record.state != PackagePreparationState::Preparing)
                && (record.state != PackagePreparationState::Ready
                    || state == PackagePreparationState::Ready)
            {
                record.state = state;
                record.updated_at = Utc::now();
                record.duration_millis =
                    self.started.elapsed().as_millis().min(u64::MAX as u128) as u64;
                record.cache_hit = cache_hit;
                record.error_summary = error_code.as_deref().and_then(|code| {
                    crate::errors::DICTIONARY
                        .iter()
                        .chain(runinator_platform::errors::DICTIONARY.iter())
                        .find(|descriptor| descriptor.code == code)
                        .map(|descriptor| descriptor.summary.into())
                });
                record.error_code = error_code;
            }
        }
        self.finished = true;
    }
}
impl Drop for PreparationObserver {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let (state, code) = if self.token.is_cancelled() {
            (
                PackagePreparationState::Canceled,
                crate::errors::INVOCATION_CANCELED.code,
            )
        } else if Instant::now() >= self.deadline {
            (
                PackagePreparationState::Failed,
                crate::errors::INVOCATION_TIMEOUT.code,
            )
        } else {
            (
                PackagePreparationState::Failed,
                crate::errors::PACKAGE_UNREADABLE.code,
            )
        };
        self.finish(state, false, Some(code.into()));
    }
}

fn insert_record(
    records: &mut Observations,
    key: String,
    record: PackagePreparationObservation,
    directory: PathBuf,
) {
    if !records.contains_key(&key) && records.len() >= MAX_OBSERVATIONS {
        let oldest = records
            .iter()
            .min_by_key(|(_, (record, _, _))| record.updated_at)
            .map(|(key, _)| key.clone());
        if let Some(oldest) = oldest {
            records.remove(&oldest);
        }
    }
    records.insert(
        key,
        (
            record,
            directory,
            NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
        ),
    );
}

/// Reset telemetry for a fresh worker activation; immutable cache contents remain reusable.
pub fn clear_preparation_observations() {
    observations()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clear();
}

#[cfg(test)]
#[path = "preparation_observer_tests.rs"]
mod tests;

/// Observe toolchain/image resolution before an exact cache identity is available.
pub(crate) fn observe_resolution<T>(
    request: &InvocationRequest,
    token: &CancellationToken,
    deadline: Instant,
    prepare: impl FnOnce() -> Result<T, SendableError>,
) -> Result<T, SendableError> {
    let mut observer = PreparationObserver::start(request, "", PathBuf::new(), token, deadline);
    let result = prepare();
    if let (Some(observer), Err(error)) = (observer.as_mut(), &result) {
        observer.failed(error);
    }
    result
}
