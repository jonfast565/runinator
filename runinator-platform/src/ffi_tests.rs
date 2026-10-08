use super::*;
use std::ffi::CString;

#[test]
fn converts_valid_ffi_strings_and_rejects_null() {
    let value = CString::new("plugin").unwrap();
    assert_eq!(
        unsafe { cstr_to_rust_string(value.as_ptr()) }.unwrap(),
        "plugin"
    );
    assert!(unsafe { cstr_to_rust_string(std::ptr::null()) }.is_err());
}

#[test]
fn reports_interior_nuls_in_file_paths() {
    let error = path_to_cstring(std::path::Path::new("bad\0path"), "request").unwrap_err();
    assert!(matches!(
        error,
        FileOperationError::InvalidPath {
            kind: "request",
            ..
        }
    ));
}

#[test]
fn rejects_invalid_utf8_without_lossy_conversion() {
    let value = CString::new(vec![0xff]).unwrap();
    let error = unsafe { cstr_to_rust_string(value.as_ptr()) }.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Other);
    assert!(error.get_ref().unwrap().is::<std::str::Utf8Error>());
}

#[test]
fn validates_request_before_response_or_invocation() {
    unsafe extern "C" fn operation(
        _: *const std::ffi::c_char,
        _: *const std::ffi::c_char,
    ) -> std::ffi::c_int {
        0
    }

    let error = unsafe {
        invoke_file_operation(
            operation,
            Some(Path::new("request\0path")),
            Path::new("response\0path"),
        )
    }
    .unwrap_err();
    assert!(matches!(
        error,
        FileOperationError::InvalidPath {
            kind: "request",
            ..
        }
    ));
}
