//! covers invocation staging permissions and runtime file preparation.

use super::*;
use runinator_sandbox::DockerRunner;
use std::time::Instant;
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
fn runtime_payload_preserves_input_and_context_without_running_source() {
    let parent = tempfile::tempdir().unwrap();
    let package = parent.path().join("package");
    fs::create_dir(&package).unwrap();
    let request = InvocationRequest {
        execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
        package_path: package,
        handler: "module.function".into(),
        runtime: runinator_models::packages::PackageRuntimeSpec::new("python3.14.7"),
        limits: Default::default(),
        input: runinator_models::json!({"name":"example"}),
        context: runinator_models::json!({"export":"run"}),
        timeout_secs: 30,
    };
    let directory = staging_dir(&request.package_path).unwrap();
    stage_invocation_payload(&directory, &request).unwrap();
    let payload: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join(INPUT_FILE)).unwrap()).unwrap();
    assert_eq!(payload["input"]["name"], "example");
    assert_eq!(payload["context"]["export"], "run");
    assert_eq!(
        read_output_value(&directory.join(OUTPUT_FILE), 1024).unwrap(),
        Value::Null
    );
}

#[test]
fn output_files_enforce_the_same_byte_budget_as_container_output() {
    let path = std::env::temp_dir().join(format!("runi-output-{}", Uuid::new_v4()));
    fs::write(&path, b"1234").unwrap();
    assert_eq!(read_output_value(&path, 4).unwrap(), Value::from(1234));
    let error = read_output_value(&path, 3).unwrap_err();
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

#[cfg(unix)]
fn host_request(directory: &Path, prepare: Vec<Vec<String>>) -> InvocationRequest {
    let package = directory.join("package");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("source.txt"), "immutable source").unwrap();
    let mut runtime = runinator_models::packages::PackageRuntimeSpec::new("custom-language");
    runtime.execution = runinator_models::packages::PackageExecutionMode::Host;
    runtime.prepare = prepare;
    runtime.command = vec![
        "sh".into(),
        "-c".into(),
        "printf '{\"answer\":42}' > \"$RUNINATOR_OUTPUT\"".into(),
    ];
    InvocationRequest {
        execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
        package_path: package,
        handler: "unused".into(),
        runtime,
        limits: Default::default(),
        input: runinator_models::json!({}),
        context: runinator_models::json!({}),
        timeout_secs: 10,
    }
}

#[cfg(unix)]
#[test]
fn preparation_only_does_not_run_the_export_and_concurrent_invocations_compile_once() {
    let temp = tempfile::tempdir().unwrap();
    let counter = temp.path().join("counter");
    let request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            format!(
                "printf 'prepared\\n' >> '{}'; sleep 0.1; printf 'ready' > '{{environment}}/built'",
                counter.display()
            ),
        ]],
    );
    let receipt = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    assert!(receipt.directory.join("built").is_file());
    assert_eq!(fs::read_to_string(&counter).unwrap(), "prepared\n");
    let requests = (0..8).map(|_| request.clone()).collect::<Vec<_>>();
    let threads = requests
        .into_iter()
        .map(|request| {
            std::thread::spawn(move || {
                HostInvocationRuntime
                    .invoke(&request, None, CancellationToken::new())
                    .unwrap()
                    .output
            })
        })
        .collect::<Vec<_>>();
    for thread in threads {
        assert_eq!(
            thread.join().unwrap(),
            runinator_models::json!({"answer":42})
        );
    }
    assert_eq!(fs::read_to_string(counter).unwrap(), "prepared\n");
    assert!(!temp.path().read_dir().unwrap().flatten().any(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .starts_with("invocation-")
    }));
}

#[cfg(unix)]
#[test]
fn failed_preparation_is_removed_and_retried_without_publishing_a_ready_marker() {
    let temp = tempfile::tempdir().unwrap();
    let attempt = temp.path().join("attempt");
    let request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            format!(
                "if [ ! -f '{}' ]; then touch '{}'; exit 7; fi; printf ready > '{{environment}}/built'",
                attempt.display(),
                attempt.display()
            ),
        ]],
    );
    let error = crate::prepare_package(&request, None, CancellationToken::new()).unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC004"
    );
    let entries = temp
        .path()
        .join(".prepared")
        .read_dir()
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .count();
    assert_eq!(entries, 0);
    assert!(
        crate::prepare_package(&request, None, CancellationToken::new())
            .unwrap()
            .directory
            .join(".ready")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn preparation_output_cannot_issue_invocation_protocol_events() {
    let temp = tempfile::tempdir().unwrap();
    let request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            "printf '%s\\n' '{\"protocol\":1,\"kind\":\"host_request\",\"id\":\"build\"}'".into(),
        ]],
    );
    let sink = Arc::new(runinator_sandbox::docker::pump::RecordingSink::default());
    crate::prepare_package(&request, Some(sink.clone()), CancellationToken::new()).unwrap();
    assert_eq!(sink.lines().len(), 1);
    assert!(sink.lines().iter().all(
        |(stream, line)| *stream == runinator_sandbox::Stream::Stderr
            && line.contains("host_request")
    ));
}

#[cfg(unix)]
#[test]
fn a_cold_preparation_waiter_shares_the_published_build_while_it_is_leased() {
    let temp = tempfile::tempdir().unwrap();
    let counter = temp.path().join("building");
    let request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            format!("printf x >> '{}'; sleep 1", counter.display()),
        ]],
    );
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let first_request = request.clone();
    let first = std::thread::spawn(move || {
        let receipt =
            crate::prepare_package(&first_request, None, CancellationToken::new()).unwrap();
        ready_tx.send(receipt.directory.clone()).unwrap();
        release_rx.recv().unwrap();
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while !counter.is_file() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(counter.is_file());
    let (second_tx, second_rx) = std::sync::mpsc::channel();
    let second = std::thread::spawn(move || {
        second_tx
            .send(
                crate::prepare_package(&request, None, CancellationToken::new())
                    .map(|receipt| receipt.directory.clone()),
            )
            .unwrap()
    });
    let first_directory = ready_rx.recv_timeout(Duration::from_secs(4)).unwrap();
    let result = second_rx.recv_timeout(Duration::from_secs(2));
    release_tx.send(()).unwrap();
    first.join().unwrap();
    second.join().unwrap();
    assert_eq!(result.unwrap().unwrap(), first_directory);
    assert_eq!(fs::read_to_string(counter).unwrap(), "x");
}

#[test]
fn structured_provider_errors_preserve_codes_and_reject_invalid_frames() {
    let temp = tempfile::tempdir().unwrap();
    assert!(super::reported_error(temp.path()).is_none());
    for (frame, expected) in [
        (
            serde_json::json!({"protocol":1,"kind":"error","code":"GIT017","key":"git.failed","message":"diagnostic"}),
            "GIT017",
        ),
        (
            serde_json::json!({"protocol":2,"kind":"error","code":"GIT017","key":"git.failed","message":"diagnostic"}),
            "FUNC007",
        ),
        (
            serde_json::json!({"protocol":1,"kind":"error","code":"bad code","key":"git.failed","message":"diagnostic"}),
            "FUNC007",
        ),
    ] {
        fs::write(
            temp.path().join("error.json"),
            serde_json::to_vec(&frame).unwrap(),
        )
        .unwrap();
        let error = super::reported_error(temp.path()).unwrap();
        assert_eq!(
            runinator_platform::errors::error_code_or_unknown(error.as_ref()),
            expected
        );
    }
    fs::write(temp.path().join("error.json"), vec![b' '; 64 * 1024 + 1]).unwrap();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(
            super::reported_error(temp.path()).unwrap().as_ref()
        ),
        "FUNC007"
    );
}

#[cfg(unix)]
#[test]
#[ignore = "requires a Node.js executable"]
fn node_shim_preserves_context_provider_errors_and_first_module_failure() {
    for (source, expected, output) in [
        (
            "export function answer(input, context) { return {answer:input.answer, export:context.export}; }",
            None,
            Some(runinator_models::json!({"answer":42,"export":"node"})),
        ),
        (
            "export function answer() { throw Object.assign(new Error('provider diagnostic'),{code:'NODE017',key:'node.failure'}); }",
            Some("NODE017"),
            None,
        ),
        (
            "export function answer() { return {value:Infinity}; }",
            Some("FUNC007"),
            None,
        ),
        (
            "throw new Error('original module diagnostic');",
            Some("FUNC004"),
            None,
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let package = temp.path().join("package");
        fs::create_dir(&package).unwrap();
        fs::write(package.join("entry.mjs"), source).unwrap();
        fs::write(
            package.join("entry.js"),
            "export function answer() { return 'must not fall back'; }",
        )
        .unwrap();
        let mut runtime = runinator_models::packages::PackageRuntimeSpec::new("node");
        runtime.execution = runinator_models::packages::PackageExecutionMode::Host;
        let request = InvocationRequest {
            execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
            package_path: package,
            handler: "entry.answer".into(),
            runtime,
            limits: Default::default(),
            input: runinator_models::json!({"answer":42}),
            context: runinator_models::json!({"export":"node"}),
            timeout_secs: 30,
        };
        let result = HostInvocationRuntime.invoke(&request, None, CancellationToken::new());
        if let Some(code) = expected {
            let error = result.unwrap_err();
            assert_eq!(
                runinator_platform::errors::error_code_or_unknown(error.as_ref()),
                code
            );
            if source.starts_with("throw ") {
                assert!(error.to_string().contains("original module diagnostic"));
            }
        } else {
            assert_eq!(result.unwrap().output, output.unwrap());
        }
    }
}

#[cfg(unix)]
#[test]
fn preparation_cannot_modify_immutable_source() {
    let temp = tempfile::tempdir().unwrap();
    let request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            "printf changed > '{package}/source.txt'".into(),
        ]],
    );
    let error = crate::prepare_package(&request, None, CancellationToken::new()).unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC003"
    );
    assert!(error.to_string().contains("immutable"));
}

#[cfg(unix)]
#[test]
fn cancellation_and_timeout_keep_their_error_codes_even_with_diagnostics() {
    for canceled in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let mut request = host_request(temp.path(), Vec::new());
        request.runtime.command = vec![
            "sh".into(),
            "-c".into(),
            "printf diagnostic >&2; sleep 30".into(),
        ];
        request.timeout_secs = 1;
        let token = CancellationToken::new();
        if canceled {
            let cancel = token.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                cancel.cancel();
            });
        }
        let started = std::time::Instant::now();
        let error = HostInvocationRuntime
            .invoke(&request, None, token)
            .unwrap_err();
        assert_eq!(
            runinator_platform::errors::error_code_or_unknown(error.as_ref()),
            if canceled { "FUNC006" } else { "FUNC005" }
        );
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}

#[cfg(unix)]
#[test]
fn native_process_service_bounds_output_and_removes_environment_keys() {
    let result = crate::run_host_process(crate::HostProcessRequest {
        inherit_environment: true,
        argv: vec![
            "sh".into(),
            "-c".into(),
            "printf '%s' \"${TEST_REMOVED-unset}\"".into(),
        ],
        working_directory: None,
        environment: [("TEST_REMOVED".into(), "secret".into())].into(),
        remove_environment: vec!["TEST_REMOVED".into()],
        timeout: Duration::from_secs(2),
        cancellation: CancellationToken::new(),
        logs: None,
    })
    .unwrap();
    assert_eq!(result["stdout"].as_str(), Some("unset\n"));
    let error = crate::run_host_process(crate::HostProcessRequest {
        inherit_environment: true,
        argv: vec![
            "sh".into(),
            "-c".into(),
            "head -c 5000000 /dev/zero | tr '\\000' x".into(),
        ],
        working_directory: None,
        environment: Default::default(),
        remove_environment: Vec::new(),
        timeout: Duration::from_secs(2),
        cancellation: CancellationToken::new(),
        logs: None,
    })
    .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC007"
    );
}

#[cfg(unix)]
#[test]
fn compiled_c_invocations_reuse_the_executable_and_source_changes_invalidate_it() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package");
    fs::create_dir(&package).unwrap();
    let source = package.join("entry.c");
    fs::write(
        &source,
        "#include <stdio.h>\nint main(void) { puts(\"{\\\"answer\\\":42}\"); return 0; }",
    )
    .unwrap();
    let mut runtime = runinator_models::packages::PackageRuntimeSpec::new("c");
    runtime.execution = runinator_models::packages::PackageExecutionMode::Host;
    let request = InvocationRequest {
        execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
        package_path: package,
        handler: "entry.c".into(),
        runtime,
        limits: Default::default(),
        input: Default::default(),
        context: Default::default(),
        timeout_secs: 30,
    };
    let first = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    let modified = fs::metadata(first.directory.join("foreign"))
        .unwrap()
        .modified()
        .unwrap();
    for _ in 0..2 {
        assert_eq!(
            HostInvocationRuntime
                .invoke(&request, None, CancellationToken::new())
                .unwrap()
                .output,
            runinator_models::json!({"answer":42})
        );
    }
    assert_eq!(
        fs::metadata(first.directory.join("foreign"))
            .unwrap()
            .modified()
            .unwrap(),
        modified
    );
    fs::write(
        &source,
        "#include <stdio.h>\nint main(void) { puts(\"{\\\"answer\\\":43}\"); return 0; }",
    )
    .unwrap();
    let second = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    assert_ne!(first.directory, second.directory);
    assert_eq!(
        HostInvocationRuntime
            .invoke(&request, None, CancellationToken::new())
            .unwrap()
            .output,
        runinator_models::json!({"answer":43})
    );
}

#[cfg(unix)]
#[test]
#[ignore = "requires a running Docker daemon and registry access"]
fn container_preparation_is_cached_and_generic_commands_work() {
    let temp = tempfile::tempdir().unwrap();
    let mut request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            "printf compiled > '{environment}/built'".into(),
        ]],
    );
    request.runtime.execution = runinator_models::packages::PackageExecutionMode::Container;
    request.runtime.image = Some("alpine:3.24".into());
    request.runtime.command = vec![
        "sh".into(),
        "-c".into(),
        "test -f /environment/built; printf '{\"answer\":42}' > \"$RUNINATOR_OUTPUT\"".into(),
    ];
    request.timeout_secs = 120;
    request.limits.timeout_seconds = 120;
    let first = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    let marker = fs::read(first.directory.join(".container-image")).unwrap();
    assert_eq!(
        DockerInvocationRuntime::new()
            .invoke(&request, None, CancellationToken::new())
            .unwrap()
            .output,
        runinator_models::json!({"answer":42})
    );
    let second = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    assert_eq!(first.directory, second.directory);
    assert_eq!(
        fs::read(second.directory.join(".container-image")).unwrap(),
        marker
    );
    let info: serde_json::Value = serde_json::from_slice(&marker).unwrap();
    assert!(info["size_bytes"].as_u64().unwrap() > 0);
    let tag = info["tag"].as_str().unwrap();
    // Simulate a process crash between completing a builder and committing/removing it.
    let builder = std::process::Command::new("docker")
        .args([
            "create",
            "--label",
            &format!("runinator.prepared-tag={tag}"),
            info["id"].as_str().unwrap(),
            "true",
        ])
        .output()
        .unwrap();
    assert!(builder.status.success());
    let builder = String::from_utf8(builder.stdout)
        .unwrap()
        .trim()
        .to_string();
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(first.directory.parent().unwrap().join(".cache.lock"))
        .unwrap();
    super::prepared_package::evict_with_capacity(first.directory.parent().unwrap(), &lock, 0)
        .unwrap();
    assert!(
        std::process::Command::new("docker")
            .args(["inspect", &builder])
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let cache = first.directory.clone();
    let base = cache.parent().unwrap().to_path_buf();
    drop(first);
    drop(second);
    super::prepared_package::evict_with_capacity(&base, &lock, 0).unwrap();
    assert!(!cache.exists());
    assert!(
        !std::process::Command::new("docker")
            .args(["inspect", &builder])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    assert!(
        !DockerRunner::new()
            .image_exists(
                tag,
                Duration::from_secs(5),
                &runinator_sandbox::never_cancelled()
            )
            .unwrap()
    );
}

#[cfg(unix)]
#[test]
fn cache_eviction_preserves_active_leases_and_removes_released_builds() {
    let temp = tempfile::tempdir().unwrap();
    let first_request = host_request(temp.path(), Vec::new());
    let first = crate::prepare_package(&first_request, None, CancellationToken::new()).unwrap();
    fs::write(
        first_request.package_path.join("source.txt"),
        "second version",
    )
    .unwrap();
    let second = crate::prepare_package(&first_request, None, CancellationToken::new()).unwrap();
    let base = temp.path().join(".prepared");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(base.join(".cache.lock"))
        .unwrap();
    super::prepared_package::evict_with_capacity(&base, &lock, 0).unwrap();
    assert!(first.directory.is_dir() && second.directory.is_dir());
    let old = first.directory.clone();
    drop(first);
    super::prepared_package::evict_with_capacity(&base, &lock, 0).unwrap();
    assert!(!old.exists());
    assert!(second.directory.is_dir());
}

#[cfg(unix)]
#[test]
#[ignore = "requires a staged managed Python runtime or explicit RUNINATOR_PYTHON"]
fn explicit_describe_uses_prepared_sdk_and_does_not_invoke_actions() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package");
    fs::create_dir(&package).unwrap();
    fs::write(package.join("actions.py"),"from runinator_sdk import action\n@action\ndef answer(value: int = 4) -> int:\n    raise RuntimeError('must not be invoked during describe')\n").unwrap();
    let mut runtime = runinator_models::packages::PackageRuntimeSpec::new("python3.14.7");
    runtime.execution = runinator_models::packages::PackageExecutionMode::Host;
    let invocation = InvocationRequest {
        execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
        package_path: package,
        handler: "actions.answer".into(),
        runtime,
        limits: Default::default(),
        input: Default::default(),
        context: Default::default(),
        timeout_secs: 60,
    };
    let manifest = crate::describe_package(
        &crate::PackageDescribeRequest {
            invocation,
            module: "actions".into(),
            name: "describe-test".into(),
            namespace: "tests".into(),
            provider: None,
        },
        None,
        CancellationToken::new(),
    )
    .unwrap();
    assert_eq!(manifest["exports"][0]["name"].as_str(), Some("answer"));
    assert_eq!(
        manifest["provider"]["actions"][0]["parameters"][0]["name"].as_str(),
        Some("value")
    );
    assert_eq!(
        manifest["runtime"]["runtime"].as_str(),
        Some("python3.14.7")
    );
}

#[cfg(unix)]
#[test]
#[ignore = "requires a staged managed Python runtime or explicit RUNINATOR_PYTHON"]
fn managed_python_invocation_preserves_provider_errors_and_rejects_invalid_output() {
    for (source, expected, output) in [
        (
            "def answer(value: int) -> dict:\n    return {'answer': value}\n",
            None,
            Some(runinator_models::json!({"answer":42})),
        ),
        (
            "from runinator_sdk import ProviderError\ndef answer(value):\n    raise ProviderError('PY017','python.failure','provider diagnostic')\n",
            Some("PY017"),
            None,
        ),
        (
            "def answer(value):\n    return {'answer': float('nan')}\n",
            Some("FUNC007"),
            None,
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let package = temp.path().join("package");
        fs::create_dir(&package).unwrap();
        fs::write(package.join("entry.py"), source).unwrap();
        let mut runtime = runinator_models::packages::PackageRuntimeSpec::new("python3.14.7");
        runtime.execution = runinator_models::packages::PackageExecutionMode::Host;
        let request = InvocationRequest {
            execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
            package_path: package,
            handler: "entry.answer".into(),
            runtime,
            limits: Default::default(),
            input: runinator_models::json!({"value":42}),
            context: Default::default(),
            timeout_secs: 30,
        };
        let result = HostInvocationRuntime.invoke(&request, None, CancellationToken::new());
        if let Some(code) = expected {
            assert_eq!(
                runinator_platform::errors::error_code_or_unknown(result.unwrap_err().as_ref()),
                code
            );
        } else {
            assert_eq!(result.unwrap().output, output.unwrap());
        }
    }
}

#[cfg(unix)]
#[test]
#[ignore = "requires network access to download official pinned Rust components"]
fn pinned_rust_is_provisioned_on_first_use_and_compiled_output_is_reused() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package");
    fs::create_dir(&package).unwrap();
    fs::write(package.join("entry.rs"), "fn main() { println!(\"42\"); }").unwrap();
    let mut runtime = runinator_models::packages::PackageRuntimeSpec::new("rust1.98.1");
    runtime.execution = runinator_models::packages::PackageExecutionMode::Host;
    runtime.prepare = vec![vec![
        "sh".into(),
        "-c".into(),
        "test \"$CARGO_HOME\" = \"{environment}/cargo-cache\"".into(),
    ]];
    let limits = runinator_models::packages::PackageResourceLimits {
        timeout_seconds: 600,
        ..Default::default()
    };
    let request = InvocationRequest {
        execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
        package_path: package,
        handler: "entry.rs".into(),
        runtime,
        limits,
        input: Default::default(),
        context: Default::default(),
        timeout_secs: 600,
    };
    let first = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    let binary = first.directory.join("foreign");
    let modified = fs::metadata(&binary).unwrap().modified().unwrap();
    assert_eq!(
        HostInvocationRuntime
            .invoke(&request, None, CancellationToken::new())
            .unwrap()
            .output,
        Value::from(42)
    );
    assert_eq!(fs::metadata(binary).unwrap().modified().unwrap(), modified);
}

#[cfg(unix)]
#[test]
fn preparation_telemetry_tracks_build_cache_hit_and_eviction_without_diagnostics() {
    use runinator_models::packages::{PackageBinding, PackagePreparationState};
    let temp = tempfile::tempdir().unwrap();
    let mut request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            "printf ready > '{environment}/built'".into(),
        ]],
    );
    let binding = PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::new_v4(),
        package_name: "test".into(),
        namespace: None,
        version_id: Uuid::new_v4(),
        version: 1,
        export_id: Uuid::new_v4(),
        export_name: "run".into(),
        artifact_digest: format!("sha256:{}", "a".repeat(64)),
        authoring_provider: None,
    };
    request.context = runinator_models::json!({"package_binding": binding});
    let receipt = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    let read = || {
        crate::preparation_observations()
            .into_iter()
            .find(|record| record.binding.export_id == binding.export_id)
            .unwrap()
    };
    assert_eq!(read().state, PackagePreparationState::Ready);
    assert!(!read().cache_hit);
    let second = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    assert!(read().cache_hit);
    let serialized = serde_json::to_string(&read()).unwrap();
    assert!(!serialized.contains(temp.path().to_str().unwrap()));
    assert!(!serialized.contains("built"));
    let directory = receipt.directory.clone();
    drop(receipt);
    drop(second);
    fs::remove_dir_all(directory).unwrap();
    assert_eq!(read().state, PackagePreparationState::Evicted);
}

#[cfg(unix)]
#[test]
fn preparation_telemetry_records_failure_and_retry_success() {
    use runinator_models::packages::{PackageBinding, PackagePreparationState};
    let temp = tempfile::tempdir().unwrap();
    let flag = temp.path().join("attempt");
    let mut request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            format!(
                "if [ ! -f '{}' ]; then touch '{}'; echo secret-diagnostic >&2; exit 1; fi",
                flag.display(),
                flag.display()
            ),
        ]],
    );
    let binding = PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::new_v4(),
        package_name: "retry".into(),
        namespace: None,
        version_id: Uuid::new_v4(),
        version: 1,
        export_id: Uuid::new_v4(),
        export_name: "run".into(),
        artifact_digest: format!("sha256:{}", "b".repeat(64)),
        authoring_provider: None,
    };
    request.context = runinator_models::json!({"package_binding": binding});
    assert!(crate::prepare_package(&request, None, CancellationToken::new()).is_err());
    let read = || {
        crate::preparation_observations()
            .into_iter()
            .find(|record| record.binding.export_id == binding.export_id)
            .unwrap()
    };
    assert_eq!(read().state, PackagePreparationState::Failed);
    assert_eq!(read().error_code.as_deref(), Some("FUNC004"));
    assert!(
        !serde_json::to_string(&read())
            .unwrap()
            .contains("secret-diagnostic")
    );
    let _receipt = crate::prepare_package(&request, None, CancellationToken::new()).unwrap();
    assert_eq!(read().state, PackagePreparationState::Ready);
    assert_eq!(read().error_code, None);
}

#[cfg(unix)]
#[test]
fn canceled_waiter_does_not_hide_a_concurrent_build_or_its_ready_receipt() {
    use runinator_models::packages::{PackageBinding, PackagePreparationState};
    let temp = tempfile::tempdir().unwrap();
    let mut request = host_request(
        temp.path(),
        vec![vec!["sh".into(), "-c".into(), "sleep 2".into()]],
    );
    let binding = PackageBinding {
        implementation: Default::default(),
        package_id: Uuid::new_v4(),
        package_name: "concurrent".into(),
        namespace: None,
        version_id: Uuid::new_v4(),
        version: 1,
        export_id: Uuid::new_v4(),
        export_name: "run".into(),
        artifact_digest: format!("sha256:{}", "c".repeat(64)),
        authoring_provider: None,
    };
    request.context = runinator_models::json!({"package_binding": binding});
    let first_request = request.clone();
    let builder = std::thread::spawn(move || {
        crate::prepare_package(&first_request, None, CancellationToken::new()).unwrap()
    });
    let read = || {
        crate::preparation_observations()
            .into_iter()
            .find(|record| {
                record.binding.export_id == binding.export_id && !record.cache_identity.is_empty()
            })
    };
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while read().is_none() && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(read().unwrap().state, PackagePreparationState::Preparing);
    let token = CancellationToken::new();
    let cancel = token.clone();
    let cancellation = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        cancel.cancel();
    });
    assert!(crate::prepare_package(&request, None, token).is_err());
    assert_eq!(read().unwrap().state, PackagePreparationState::Preparing);
    cancellation.join().unwrap();
    let _receipt = builder.join().unwrap();
    assert_eq!(read().unwrap().state, PackagePreparationState::Ready);
}

#[cfg(unix)]
#[test]
fn preparation_cancellation_and_timeout_are_observed_without_build_output() {
    use runinator_models::packages::PackagePreparationState;
    for canceled in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let mut request = host_request(
            temp.path(),
            vec![vec![
                "sh".into(),
                "-c".into(),
                "printf private-diagnostic >&2; sleep 30".into(),
            ]],
        );
        let export_id = Uuid::new_v4();
        request.context = runinator_models::json!({"package_binding": {"package_id": Uuid::new_v4(), "package_name": "cancel", "version_id": Uuid::new_v4(), "version": 1, "export_id": export_id, "export_name": "run", "artifact_digest": format!("sha256:{}", "d".repeat(64))}});
        request.timeout_secs = 1;
        let token = CancellationToken::new();
        let cancel = token.clone();
        let cancellation = std::thread::spawn(move || {
            if canceled {
                std::thread::sleep(Duration::from_millis(100));
                cancel.cancel();
            }
        });
        assert!(crate::prepare_package(&request, None, token).is_err());
        cancellation.join().unwrap();
        let observation = crate::preparation_observations()
            .into_iter()
            .find(|record| record.binding.export_id == export_id)
            .unwrap();
        assert_eq!(
            observation.state,
            if canceled {
                PackagePreparationState::Canceled
            } else {
                PackagePreparationState::Failed
            }
        );
        assert_eq!(
            observation.error_code.as_deref(),
            Some(if canceled { "FUNC006" } else { "FUNC005" })
        );
        assert!(
            !serde_json::to_string(&observation)
                .unwrap()
                .contains("private-diagnostic")
        );
    }
}

#[cfg(unix)]
#[test]
fn restrictive_or_missing_policy_cannot_prepare_or_execute_on_host() {
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("executed");
    let mut request = host_request(
        temp.path(),
        vec![vec![
            "sh".into(),
            "-c".into(),
            format!("touch '{}'", marker.display()),
        ]],
    );
    request.execution_policy = runinator_models::packages::PackageExecutionPolicy::ContainerOnly;
    let error = HostInvocationRuntime
        .invoke(&request, None, CancellationToken::new())
        .unwrap_err();
    assert_eq!(
        runinator_platform::errors::error_code_or_unknown(error.as_ref()),
        "FUNC001"
    );
    assert!(!marker.exists());
    let error = HostInvocationRuntime
        .prepare(
            &request,
            Arc::new(process_logs::ProcessLogs {
                sink: None,
                tail: std::sync::Mutex::new(std::collections::VecDeque::new()),
                capture: std::sync::Mutex::new(None),
                truncated: std::sync::atomic::AtomicBool::new(false),
            }),
            Instant::now() + Duration::from_secs(5),
            &CancellationToken::new(),
        )
        .err()
        .unwrap();
    assert!(error.to_string().contains("policy"));
    assert!(!marker.exists());
}
