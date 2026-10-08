//! File ABI serialization, failure status, and adapter invocation ordering.

use super::*;
use std::cell::{Cell, RefCell};
use std::ffi::CString;
use std::sync::atomic::{AtomicU64, Ordering};

thread_local! {
    static CONSTRUCTIONS: Cell<usize> = const { Cell::new(0) };
    static EXPECTED_AT_DROP: RefCell<Option<(std::path::PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
}

struct TestAdapter;

impl Default for TestAdapter {
    fn default() -> Self {
        CONSTRUCTIONS.with(|count| count.set(count.get() + 1));
        Self
    }
}

impl Drop for TestAdapter {
    fn drop(&mut self) {
        EXPECTED_AT_DROP.with(|expected| {
            let Some((path, bytes)) = expected.borrow_mut().take() else {
                return;
            };
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        });
    }
}

impl Adapter for TestAdapter {
    fn metadata(&self) -> runinator_models::orchestration::AdapterKindMetadata {
        serde_json::from_value(serde_json::json!({
            "kind": "test", "version": "1", "display_name": "Test"
        }))
        .unwrap()
    }

    fn validate(
        &self,
        _request: contract::AdapterValidationRequest,
    ) -> contract::AdapterValidationResponse {
        contract::AdapterValidationResponse::default()
    }

    fn handle(&self, request: contract::AdapterRequest) -> contract::AdapterResponse {
        contract::AdapterResponse::rejected(request.body_base64)
    }
}

fn with_files(test: impl FnOnce(&std::path::Path, &CString, &CString)) {
    struct Directory(std::path::PathBuf);
    impl Drop for Directory {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let directory = Directory(std::env::temp_dir().join(format!(
        "runinator-adapter-sdk-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )));
    std::fs::create_dir(&directory.0).unwrap();
    let request = CString::new(directory.0.join("request.json").to_str().unwrap()).unwrap();
    let response = CString::new(directory.0.join("response.json").to_str().unwrap()).unwrap();
    CONSTRUCTIONS.with(|count| count.set(0));
    test(&directory.0, &request, &response);
}

#[test]
fn file_operations_preserve_response_contracts() {
    with_files(|directory, request, response| {
        // SAFETY: the owned C strings remain valid throughout each call.
        unsafe {
            assert_eq!(write_metadata::<TestAdapter>(response.as_ptr()), 0);
            let metadata: contract::AdapterMetadataEnvelope =
                serde_json::from_slice(&std::fs::read(directory.join("response.json")).unwrap())
                    .unwrap();
            assert_eq!(metadata.abi_version, contract::ADAPTER_ABI_VERSION);
            assert_eq!(metadata.metadata.kind, "test");

            std::fs::write(
                directory.join("request.json"),
                br#"{"body_base64":"payload"}"#,
            )
            .unwrap();
            assert_eq!(
                handle_files::<TestAdapter>(request.as_ptr(), response.as_ptr()),
                0
            );
            let handled: contract::AdapterResponse =
                serde_json::from_slice(&std::fs::read(directory.join("response.json")).unwrap())
                    .unwrap();
            assert!(!handled.verified);
            assert_eq!(handled.errors, ["payload"]);

            std::fs::write(
                directory.join("request.json"),
                br#"{"transport":"webhook"}"#,
            )
            .unwrap();
            assert_eq!(
                validate_files::<TestAdapter>(request.as_ptr(), response.as_ptr()),
                0
            );
            assert_eq!(
                std::fs::read(directory.join("response.json")).unwrap(),
                br#"{"issues":[]}"#
            );

            std::fs::write(directory.join("request.json"), b"{}").unwrap();
            assert_eq!(
                poll_files::<TestAdapter>(request.as_ptr(), response.as_ptr()),
                0
            );
            let polled: contract::AdapterPollResponse =
                serde_json::from_slice(&std::fs::read(directory.join("response.json")).unwrap())
                    .unwrap();
            assert_eq!(
                polled.error.as_deref(),
                Some("adapter does not support polling")
            );
            assert_eq!(polled.checkpoint, serde_json::Value::Null);
            assert!(polled.events.is_empty());
        }
        CONSTRUCTIONS.with(|count| assert_eq!(count.get(), 4));
    });
}

#[test]
fn failures_before_decoding_do_not_construct_adapter_or_overwrite_response() {
    with_files(|directory, request, response| {
        std::fs::write(directory.join("response.json"), b"unchanged").unwrap();
        // SAFETY: null pointers are rejected by the owned conversion helper; other pointers are valid C strings.
        unsafe {
            assert_eq!(
                handle_files::<TestAdapter>(std::ptr::null(), response.as_ptr()),
                1
            );
            assert_eq!(
                handle_files::<TestAdapter>(request.as_ptr(), response.as_ptr()),
                1
            );
            std::fs::write(directory.join("request.json"), b"invalid JSON").unwrap();
            assert_eq!(
                validate_files::<TestAdapter>(request.as_ptr(), response.as_ptr()),
                1
            );
            assert_eq!(
                poll_files::<TestAdapter>(request.as_ptr(), response.as_ptr()),
                1
            );
            std::fs::write(
                directory.join("request.json"),
                br#"{"body_base64":"payload"}"#,
            )
            .unwrap();
            assert_eq!(
                handle_files::<TestAdapter>(request.as_ptr(), std::ptr::null()),
                1
            );
            assert_eq!(write_metadata::<TestAdapter>(std::ptr::null()), 1);
        }
        CONSTRUCTIONS.with(|count| assert_eq!(count.get(), 0));
        assert_eq!(
            std::fs::read(directory.join("response.json")).unwrap(),
            b"unchanged"
        );
    });
}

#[test]
fn write_failure_occurs_after_adapter_invocation() {
    with_files(|directory, request, _response| {
        std::fs::write(directory.join("request.json"), b"{}").unwrap();
        let response = CString::new(directory.to_str().unwrap()).unwrap();
        // SAFETY: both owned C strings remain valid throughout the call.
        assert_eq!(
            unsafe { poll_files::<TestAdapter>(request.as_ptr(), response.as_ptr()) },
            1
        );
        CONSTRUCTIONS.with(|count| assert_eq!(count.get(), 1));
    });
}

#[test]
fn adapter_is_dropped_after_response_is_written() {
    with_files(|directory, request, response| {
        std::fs::write(directory.join("request.json"), b"{}").unwrap();
        EXPECTED_AT_DROP.with(|expected| {
            *expected.borrow_mut() = Some((
                directory.join("response.json"),
                br#"{"events":[],"checkpoint":null,"error":"adapter does not support polling"}"#
                    .to_vec(),
            ));
        });
        // SAFETY: both owned C strings remain valid throughout the call.
        assert_eq!(
            unsafe { poll_files::<TestAdapter>(request.as_ptr(), response.as_ptr()) },
            0
        );
        EXPECTED_AT_DROP.with(|expected| assert!(expected.borrow().is_none()));
    });
}
