//! SDK for filesystem-installed orchestration adapters.

pub use runinator_adapter_contract as contract;

mod adapter;
pub use adapter::Adapter;

use serde::{Serialize, de::DeserializeOwned};

/// Export the stable file-based ABI for an [`Adapter`] implementation.
#[macro_export]
macro_rules! export_adapter {
    ($adapter:ty, $name:literal) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn runinator_adapter_abi_version() -> u32 {
            $crate::contract::ADAPTER_ABI_VERSION
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn runinator_adapter_name() -> *const ::std::ffi::c_char {
            concat!($name, "\0").as_ptr().cast()
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn runinator_adapter_metadata(
            _request_path: *const ::std::ffi::c_char,
            response_path: *const ::std::ffi::c_char,
        ) -> i32 {
            $crate::write_metadata::<$adapter>(response_path)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn runinator_adapter_handle(
            request_path: *const ::std::ffi::c_char,
            response_path: *const ::std::ffi::c_char,
        ) -> i32 {
            $crate::handle_files::<$adapter>(request_path, response_path)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn runinator_adapter_validate(
            request_path: *const ::std::ffi::c_char,
            response_path: *const ::std::ffi::c_char,
        ) -> i32 {
            $crate::validate_files::<$adapter>(request_path, response_path)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn runinator_adapter_poll(
            request_path: *const ::std::ffi::c_char,
            response_path: *const ::std::ffi::c_char,
        ) -> i32 {
            $crate::poll_files::<$adapter>(request_path, response_path)
        }
    };
}

/// Called by the generated ABI wrapper for draft configuration validation.
///
/// # Safety
///
/// Both pointers must be non-null and point to valid, NUL-terminated filesystem paths for the
/// duration of this call.
pub unsafe fn validate_files<T: Adapter>(
    request_path: *const std::ffi::c_char,
    response_path: *const std::ffi::c_char,
) -> i32 {
    // SAFETY: the caller upholds the file-path pointer contract.
    unsafe {
        invoke_files::<T, _, _>(
            request_path,
            response_path,
            |adapter, request: contract::AdapterValidationRequest| adapter.validate(request),
        )
    }
}

/// Called by the generated ABI wrapper; plugins should use [`export_adapter!`] instead.
///
/// # Safety
///
/// `response_path` must be non-null and point to a valid, NUL-terminated filesystem path for the
/// duration of this call.
pub unsafe fn write_metadata<T: Adapter>(response_path: *const std::ffi::c_char) -> i32 {
    let result = (|| {
        // SAFETY: the adapter host passes a non-null, NUL-terminated path for this invocation.
        let response = unsafe { contract::cstr_to_rust_string(response_path) }?;
        let envelope = contract::AdapterMetadataEnvelope {
            abi_version: contract::ADAPTER_ABI_VERSION,
            metadata: T::default().metadata(),
        };
        write_response(response, &envelope)
    })();
    i32::from(result.is_err())
}

/// Called by the generated ABI wrapper; plugins should use [`export_adapter!`] instead.
///
/// # Safety
///
/// Both pointers must be non-null and point to valid, NUL-terminated filesystem paths for the
/// duration of this call.
pub unsafe fn handle_files<T: Adapter>(
    request_path: *const std::ffi::c_char,
    response_path: *const std::ffi::c_char,
) -> i32 {
    // SAFETY: the caller upholds the file-path pointer contract.
    unsafe {
        invoke_files::<T, _, _>(
            request_path,
            response_path,
            |adapter, request: contract::AdapterRequest| adapter.handle(request),
        )
    }
}

/// Called by the generated ABI wrapper for a durable polling invocation.
///
/// # Safety
///
/// Both pointers must be non-null and point to valid, NUL-terminated filesystem paths for the
/// duration of this call.
pub unsafe fn poll_files<T: Adapter>(
    request_path: *const std::ffi::c_char,
    response_path: *const std::ffi::c_char,
) -> i32 {
    // SAFETY: the caller upholds the file-path pointer contract.
    unsafe {
        invoke_files::<T, _, _>(
            request_path,
            response_path,
            |adapter, request: contract::AdapterPollRequest| adapter.poll(request),
        )
    }
}

// Path conversion precedes file reading; the adapter lives through serialization and writing.
unsafe fn invoke_files<T: Adapter, Request: DeserializeOwned, Response: Serialize>(
    request_path: *const std::ffi::c_char,
    response_path: *const std::ffi::c_char,
    invoke: impl FnOnce(&T, Request) -> Response,
) -> i32 {
    let result = (|| {
        // SAFETY: the caller upholds the file-path pointer contract.
        let request = unsafe { contract::cstr_to_rust_string(request_path) }?;
        // SAFETY: the caller upholds the same contract for the response path.
        let response = unsafe { contract::cstr_to_rust_string(response_path) }?;
        let request = serde_json::from_slice(&std::fs::read(request)?)?;
        let adapter = T::default();
        write_response(response, &invoke(&adapter, request))
    })();
    i32::from(result.is_err())
}

fn write_response(
    path: String,
    response: &impl Serialize,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, serde_json::to_vec(response)?)?;
    Ok(())
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod lib_tests;
