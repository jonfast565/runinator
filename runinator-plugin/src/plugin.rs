use crate::ffi::{
    FileOperationError, FileOperationFn, NameFn, call_symbol, cstr_to_rust_string, find_marker,
    invoke_file_operation,
};
use libloading::{Library, Symbol};
use log::{debug, warn};
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::validate_provider_metadata;
use runinator_models::runs::ProviderExecutionEvent;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::ProviderExecutionResponse;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::cancellation_token::CancellationToken;
use runinator_platform::errors::SendableError;
use runinator_platform::time;
use std::{
    ffi::c_int,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use crate::provider::{Provider, ProviderEventSink};

const PLUGIN_MARKER_FN_NAME: &str = "runinator_marker\0";
const PLUGIN_NAME_FN_NAME: &str = "name\0";
const PLUGIN_METADATA_FN_NAME: &str = "metadata\0";
const PLUGIN_ABI_VERSION_FN_NAME: &str = "runinator_abi_version\0";
const PLUGIN_SERVICE_CALL_FN_NAME: &str = "call_service\0";

type PluginMetadataFn = NameFn;
type PluginAbiVersionFn = unsafe extern "C" fn() -> c_int;

#[derive(Clone)]
pub struct Plugin {
    pub file_name: PathBuf,
    pub name: String,
}

impl Provider for Plugin {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn metadata(&self) -> ProviderMetadata {
        self.plugin_metadata().unwrap_or_else(|err| {
            warn!("Failed to load plugin metadata for {}: {}", self.name, err);
            ProviderMetadata {
                name: self.name.clone(),
                actions: vec![],
                metadata: Default::default(),
            }
        })
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        sink: Option<Arc<dyn ProviderEventSink>>,
        token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        // cancellation crosses the ffi boundary cooperatively: the host touches a sentinel file an
        // abi-2 plugin polls. abi-1 plugins simply ignore it and run to completion as before.
        self.plugin_service_call(request, sink, token)
    }
}

impl Plugin {
    pub fn new(path: &PathBuf) -> Result<Self, SendableError> {
        let lib = unsafe { Library::new(path)? };

        let marker_result = unsafe {
            find_marker(
                &lib,
                PLUGIN_MARKER_FN_NAME.as_bytes(),
                |marker: unsafe extern "C" fn() -> c_int| marker(),
            )?
        };
        if marker_result != 1 {
            return Err(crate::errors::MARKER_INVALID.bare());
        }

        let name =
            unsafe { call_symbol(&lib, PLUGIN_NAME_FN_NAME.as_bytes(), |name: NameFn| name())? };
        let abi_version = unsafe {
            call_symbol(
                &lib,
                PLUGIN_ABI_VERSION_FN_NAME.as_bytes(),
                |version: PluginAbiVersionFn| version(),
            )?
        };
        // abi 1 is the floor; abi 2 additionally polls the host cancel-signal file (a sibling
        // `cancel.signal` of the request's `events_jsonl_path`) for cooperative cancellation. the
        // host always touches that file on cancel, so newer hosts stay compatible with abi-1 plugins.
        if abi_version < 1 {
            return Err(crate::errors::ABI_UNSUPPORTED
                .error(format!("ABI {abi_version} found; ABI 1 is required")));
        }
        let _: Symbol<FileOperationFn> =
            unsafe { lib.get(PLUGIN_SERVICE_CALL_FN_NAME.as_bytes())? };

        // SAFETY: `name` was returned by the plugin's validated ABI symbol.
        let name_str_buf = unsafe { cstr_to_rust_string(name) }?;

        Ok(Plugin {
            name: name_str_buf,
            file_name: path.clone(),
        })
    }

    fn plugin_service_call(
        &self,
        request: ProviderExecutionRequest,
        sink: Option<Arc<dyn ProviderEventSink>>,
        token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let request_path = unique_temp_file("request", "json");
        let response_path = unique_temp_file("response", "json");

        prepare_request_file(&request, &request_path)?;

        let stop = Arc::new(AtomicBool::new(false));
        let poller = sink.map(|sink| {
            let events_path = PathBuf::from(request.events_jsonl_path.clone());
            let stop = Arc::clone(&stop);
            thread::spawn(move || poll_events_until_stopped(events_path, sink, stop))
        });
        // relay the host cancellation token to the plugin by touching its sentinel file. a slow or
        // already-cancelled token still writes the file before the plugin's first poll.
        let canceller = request.cancel_signal_path().map(|signal_path| {
            let stop = Arc::clone(&stop);
            let token = token.clone();
            thread::spawn(move || signal_cancel_until_stopped(signal_path, token, stop))
        });

        let result = unsafe {
            let lib = Library::new(self.file_name.clone())?;
            let service_call_symbol: Symbol<FileOperationFn> =
                lib.get(PLUGIN_SERVICE_CALL_FN_NAME.as_bytes())?;
            invoke_file_operation(*service_call_symbol, Some(&request_path), &response_path)
        };

        stop.store(true, Ordering::Relaxed);
        if let Some(poller) = poller
            && let Ok(Err(err)) = poller.join()
        {
            warn!("Plugin event poller failed: {}", err);
        }
        if let Some(canceller) = canceller {
            let _ = canceller.join();
        }

        if let Err(error) = result {
            return Err(plugin_file_operation_error(error));
        }

        let response_file = File::open(&response_path)?;
        let response: ProviderExecutionResponse = serde_json::from_reader(response_file)?;
        Ok(response.into())
    }

    fn plugin_metadata(&self) -> Result<ProviderMetadata, SendableError> {
        let lib = unsafe { Library::new(self.file_name.clone())? };
        let metadata = unsafe {
            call_symbol(
                &lib,
                PLUGIN_METADATA_FN_NAME.as_bytes(),
                |metadata: PluginMetadataFn| metadata(),
            )?
        };
        // SAFETY: `metadata` was returned by the plugin's validated ABI symbol.
        let metadata = unsafe { cstr_to_rust_string(metadata) }?;
        let mut metadata: ProviderMetadata = serde_json::from_str(&metadata)?;
        if metadata.name.trim().is_empty() {
            metadata.name = self.name.clone();
        }
        validate_provider_metadata(&metadata).map_err(|err| {
            crate::errors::METADATA_INVALID.error(format!("{}: {err}", self.name))
        })?;
        Ok(metadata)
    }
}

fn prepare_request_file(
    request: &ProviderExecutionRequest,
    request_path: &std::path::Path,
) -> Result<(), SendableError> {
    if let Some(parent) = request_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = PathBuf::from(&request.events_jsonl_path).parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir_all(&request.artifact_dir)?;
    fs::write(request_path, serde_json::to_vec_pretty(request)?)?;

    Ok(())
}

fn plugin_file_operation_error(error: FileOperationError) -> SendableError {
    match error {
        FileOperationError::InvalidPath { kind, path, source } => crate::errors::PATH_INVALID
            .error(format!(
                "{kind} path contains an interior nul byte: {} ({source})",
                path.display()
            )),
        FileOperationError::Failed => crate::errors::EXECUTION_FAILED.bare(),
    }
}

fn unique_temp_file(kind: &str, extension: &str) -> PathBuf {
    runinator_platform::app_data::app_data_path("plugin/tmp")
        .unwrap_or_else(|_| std::env::temp_dir().join("runinator-plugin"))
        .join(format!(
            "{}-{}-{}.{}",
            kind,
            std::process::id(),
            time::unix_timestamp_nanos(),
            extension
        ))
}

// poll the host cancellation token and, on cancellation, touch the sentinel file an abi-2 plugin
// watches. exits once the ffi call returns (`stop` set) so a finished plugin never sees a late file.
fn signal_cancel_until_stopped(
    signal_path: PathBuf,
    token: CancellationToken,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        if !token.is_cancelled() {
            thread::sleep(Duration::from_millis(100));
            continue;
        }
        if let Err(err) = fs::write(&signal_path, b"1") {
            warn!(
                "Failed to write plugin cancel signal {}: {}",
                signal_path.display(),
                err
            );
        }
        return;
    }
}

fn poll_events_until_stopped(
    events_path: PathBuf,
    sink: Arc<dyn ProviderEventSink>,
    stop: Arc<AtomicBool>,
) -> Result<(), SendableError> {
    let mut offset = 0;
    while !stop.load(Ordering::Relaxed) {
        offset = poll_events_once(&events_path, offset, sink.as_ref())?;
        thread::sleep(Duration::from_millis(100));
    }
    poll_events_once(&events_path, offset, sink.as_ref())?;
    Ok(())
}

fn poll_events_once(
    events_path: &PathBuf,
    offset: u64,
    sink: &dyn ProviderEventSink,
) -> Result<u64, SendableError> {
    let Ok(mut file) = OpenOptions::new().read(true).open(events_path) else {
        return Ok(offset);
    };
    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::new(file);
    let mut current_offset = offset;
    let mut line = String::new();
    loop {
        line.clear();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            break;
        }
        current_offset += bytes as u64;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<ProviderExecutionEvent>(trimmed) {
            Ok(event) => sink.emit(event),
            Err(err) => debug!("Ignoring malformed plugin event: {}", err),
        }
    }
    Ok(current_offset)
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
