//! covers invocation staging permissions and runtime file preparation.

use super::*;
use uuid::Uuid;

#[cfg(unix)]
#[test]
fn staged_runtime_keeps_the_directory_private_and_the_output_writable() {
    let parent = std::env::temp_dir().join(format!("runi-function-runtime-{}", Uuid::new_v4()));
    let package = parent.join("package");
    fs::create_dir_all(&package).unwrap();

    let runtime = staging_dir(&package).unwrap();
    let output = runtime.join(OUTPUT_FILE);
    write_output_file(&output).unwrap();

    assert_eq!(
        fs::metadata(&runtime).unwrap().permissions().mode() & 0o777,
        0o711
    );
    assert_eq!(
        fs::metadata(&output).unwrap().permissions().mode() & 0o777,
        0o666
    );

    let _ = fs::remove_dir_all(parent);
}

#[test]
fn runtime_preparation_preserves_payload_and_setup_selection() {
    let parent = std::env::temp_dir().join(format!("runi-function-files-{}", Uuid::new_v4()));
    let package = parent.join("package");
    fs::create_dir_all(&package).unwrap();
    let mut request = InvocationRequest {
        package_path: package,
        handler: "src.handler.run".into(),
        runtime: runinator_models::functions::FunctionRuntimeSpec::new("python3.13"),
        limits: Default::default(),
        input: runinator_models::json!({ "name": "example" }),
        context: runinator_models::json!({ "export": "run" }),
        timeout_secs: 30,
    };
    let (adapter, _) = adapter_for(&request.runtime.runtime).unwrap();
    for setup in [None, Some(" \n"), Some("echo setup\n")] {
        request.runtime.setup_script = setup.map(str::to_string);
        let directory = staging_dir(&request.package_path).unwrap();
        let command = prepare_runtime_files(&directory, adapter, &request).unwrap();
        assert_eq!(
            fs::read_to_string(directory.join(adapter.shim_filename())).unwrap(),
            adapter.shim_source()
        );
        let payload: serde_json::Value =
            serde_json::from_slice(&fs::read(directory.join(INPUT_FILE)).unwrap()).unwrap();
        assert_eq!(payload["input"]["name"], "example");
        assert_eq!(payload["context"]["export"], "run");
        assert_eq!(
            read_output(
                &directory.join(OUTPUT_FILE),
                SandboxLimits::default().max_output_bytes
            )
            .unwrap(),
            Value::Null
        );
        if setup.is_some_and(|script| !script.trim().is_empty()) {
            assert_eq!(
                fs::read_to_string(directory.join(SETUP_FILE)).unwrap(),
                setup.unwrap()
            );
            assert_eq!(command, setup_wrapped_command(adapter.command(RUNTIME_DIR)));
        } else {
            assert!(!directory.join(SETUP_FILE).exists());
            assert_eq!(command, adapter.command(RUNTIME_DIR));
        }
    }
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn output_files_enforce_the_same_byte_budget_as_container_output() {
    let path = std::env::temp_dir().join(format!("runi-output-{}", Uuid::new_v4()));
    fs::write(&path, b"1234").unwrap();
    assert_eq!(read_output(&path, 4).unwrap(), Value::from(1234));
    let error = read_output(&path, 3).unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC007"
    );
    fs::remove_file(path).unwrap();
}

#[test]
fn invocation_staging_is_removed_when_preparation_fails() {
    let parent = std::env::temp_dir().join(format!("runi-function-cleanup-{}", Uuid::new_v4()));
    let package = parent.join("package");
    fs::create_dir_all(&package).unwrap();
    let mut path = std::path::PathBuf::new();
    let result = (|| -> Result<(), SendableError> {
        let directory = staging_dir(&package)?;
        path = directory.path().to_path_buf();
        fs::create_dir(directory.join(OUTPUT_FILE)).unwrap();
        write_output_file(&directory.join(OUTPUT_FILE))?;
        Ok(())
    })();
    assert!(result.is_err());
    assert!(!path.exists());
    assert!(package.exists());
    fs::remove_dir_all(parent).unwrap();
}
