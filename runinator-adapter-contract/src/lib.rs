//! Versioned, JSON-only boundary between the adapter host and adapter plugins.
//!
//! The host invokes these symbols only in a disposable child process. Paths point at bounded JSON
//! files so neither Rust layout nor allocator ownership crosses the dynamic-library boundary.

use std::collections::BTreeMap;

use runinator_models::orchestration::{
    AdapterAuthentication, AdapterKindMetadata, AdapterTransport, NormalizedAdapterEvent,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ADAPTER_ABI_VERSION: u32 = 2;
pub const MARKER_SYMBOL: &[u8] = b"runinator_adapter_abi_version\0";
pub const NAME_SYMBOL: &[u8] = b"runinator_adapter_name\0";
pub const METADATA_SYMBOL: &[u8] = b"runinator_adapter_metadata\0";
pub const HANDLE_SYMBOL: &[u8] = b"runinator_adapter_handle\0";
pub const POLL_SYMBOL: &[u8] = b"runinator_adapter_poll\0";
pub const VALIDATE_SYMBOL: &[u8] = b"runinator_adapter_validate\0";

mod authentication;
pub use authentication::{verify_bearer, verify_hmac_sha256};

pub use runinator_plugin::ffi::{
    FileOperationError, FileOperationFn, MarkerFn, NameFn, call_symbol, cstr_to_rust_string,
    find_marker, invoke_file_operation, path_to_cstring,
};

mod adapter_validation_severity;
pub use adapter_validation_severity::AdapterValidationSeverity;

mod adapter_request;
pub use adapter_request::AdapterRequest;

mod adapter_response;
pub use adapter_response::AdapterResponse;

mod adapter_immediate_response;
pub use adapter_immediate_response::AdapterImmediateResponse;

mod adapter_validation_request;
pub use adapter_validation_request::AdapterValidationRequest;

mod adapter_validation_issue;
pub use adapter_validation_issue::AdapterValidationIssue;

mod adapter_validation_response;
pub use adapter_validation_response::AdapterValidationResponse;

mod adapter_poll_request;
pub use adapter_poll_request::AdapterPollRequest;

mod adapter_poll_response;
pub use adapter_poll_response::AdapterPollResponse;

mod adapter_metadata_envelope;
pub use adapter_metadata_envelope::AdapterMetadataEnvelope;

mod stream_checkpoints;
pub use stream_checkpoints::{StreamCheckpoints, StreamScope};
