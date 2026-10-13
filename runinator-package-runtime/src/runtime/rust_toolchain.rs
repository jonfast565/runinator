use super::process_logs::ProcessLogs;
use crate::errors::{
    INVOCATION_CANCELED, INVOCATION_TIMEOUT, PACKAGE_UNREADABLE, RUNTIME_UNAVAILABLE,
};
use fs2::FileExt;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

/// Provision only official, checksummed pinned components; never execute an installer from source.
pub(super) fn ensure(
    base: &Path,
    logs: Arc<ProcessLogs>,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<PathBuf, SendableError> {
    if let Some(directory) = runinator_platform::env::non_empty("RUNINATOR_RUST_TOOLCHAIN") {
        let directory = PathBuf::from(directory);
        if directory
            .join(format!("bin/rustc{}", std::env::consts::EXE_SUFFIX))
            .is_file()
            && directory
                .join(format!("bin/cargo{}", std::env::consts::EXE_SUFFIX))
                .is_file()
        {
            return Ok(directory);
        }
        return Err(RUNTIME_UNAVAILABLE
            .error("RUNINATOR_RUST_TOOLCHAIN must contain bin/rustc and bin/cargo"));
    }
    let target = host_target()?;
    let distribution: serde_json::Value =
        serde_json::from_str(include_str!("rust_toolchains.json"))
            .map_err(|error| RUNTIME_UNAVAILABLE.error(error.to_string()))?;
    let components = distribution["targets"][target].as_object().ok_or_else(|| {
        RUNTIME_UNAVAILABLE.error("managed Rust is unavailable for this host architecture")
    })?;
    let toolchains = base.join(".toolchains");
    fs::create_dir_all(&toolchains).map_err(unreadable)?;
    let root = toolchains.join(format!("rust-1.98.1-{target}"));
    let lease = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(toolchains.join(format!("rust-1.98.1-{target}.lock")))
        .map_err(unreadable)?;
    loop {
        check(deadline, token)?;
        match lease.try_lock_exclusive() {
            Ok(()) => break,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(error) => return Err(unreadable(error)),
        }
    }
    if root.join(".ready").is_file() {
        return Ok(root);
    }
    let temporary = toolchains.join(format!(".rust-{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir(&temporary).map_err(unreadable)?;
    let preparation = (|| {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|error| RUNTIME_UNAVAILABLE.error(error.to_string()))?;
        for (component, info) in components {
            check(deadline, token)?;
            if let Some(sink) = &logs.sink {
                sink.line(
                    runinator_sandbox::Stream::Stderr,
                    &format!("Preparing pinned Rust 1.98.1 {component} toolchain"),
                );
            }
            let archive = temporary.join(format!("{component}.tar.gz"));
            let url = info["url"]
                .as_str()
                .ok_or_else(|| RUNTIME_UNAVAILABLE.error("invalid managed compiler URL"))?;
            let expected = info["sha256"]
                .as_str()
                .ok_or_else(|| RUNTIME_UNAVAILABLE.error("invalid managed compiler digest"))?;
            let mut response = client
                .get(url)
                .timeout(deadline.saturating_duration_since(Instant::now()))
                .send()
                .and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|error| {
                    if error.is_timeout() {
                        INVOCATION_TIMEOUT.error("Rust provisioning deadline expired")
                    } else {
                        RUNTIME_UNAVAILABLE.error(error.to_string())
                    }
                })?;
            let mut output = File::create(&archive).map_err(unreadable)?;
            let mut bytes = 0u64;
            let mut chunk = [0; 64 * 1024];
            loop {
                check(deadline, token)?;
                let count = response.read(&mut chunk).map_err(unreadable)?;
                if count == 0 {
                    break;
                }
                bytes = bytes.saturating_add(count as u64);
                if bytes > 512 * 1024 * 1024 {
                    return Err(
                        RUNTIME_UNAVAILABLE.error("compiler download exceeds its byte budget")
                    );
                }
                output.write_all(&chunk[..count]).map_err(unreadable)?;
            }
            output.sync_all().map_err(unreadable)?;
            let digest =
                runinator_hash::sha256_reader(&mut File::open(&archive).map_err(unreadable)?)
                    .map_err(unreadable)?;
            let actual = digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            if actual != expected {
                return Err(RUNTIME_UNAVAILABLE.error("managed compiler checksum mismatch"));
            }
            let extracted = temporary.join(format!("extract-{component}"));
            fs::create_dir(&extracted).map_err(unreadable)?;
            let decoder = flate2::read::GzDecoder::new(File::open(&archive).map_err(unreadable)?);
            let mut tar = tar::Archive::new(decoder);
            let prefix = format!("{component}-1.98.1-{target}");
            for entry in tar.entries().map_err(unreadable)? {
                check(deadline, token)?;
                let mut entry = entry.map_err(unreadable)?;
                let path = entry.path().map_err(unreadable)?.into_owned();
                if !path.starts_with(&prefix)
                    || path.components().any(|component| {
                        matches!(
                            component,
                            std::path::Component::ParentDir
                                | std::path::Component::RootDir
                                | std::path::Component::Prefix(_)
                        )
                    })
                {
                    return Err(RUNTIME_UNAVAILABLE.error("compiler archive has an invalid path"));
                }
                entry.unpack_in(&extracted).map_err(unreadable)?;
            }
            let source = extracted.join(prefix).join(if component == "rust-std" {
                format!("rust-std-{target}")
            } else {
                component.clone()
            });
            copy_tree(&source, &temporary.join("toolchain"), deadline, token)?;
            fs::remove_file(archive).map_err(unreadable)?;
            fs::remove_dir_all(extracted).map_err(unreadable)?;
        }
        fs::write(
            temporary.join("toolchain/.ready"),
            distribution["version"].as_str().unwrap_or_default(),
        )
        .map_err(unreadable)?;
        if root.exists() {
            fs::remove_dir_all(&root).map_err(unreadable)?;
        }
        fs::rename(temporary.join("toolchain"), &root).map_err(unreadable)
    })();
    let _ = fs::remove_dir_all(temporary);
    preparation?;
    Ok(root)
}

fn copy_tree(
    source: &Path,
    target: &Path,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<(), SendableError> {
    fs::create_dir_all(target).map_err(unreadable)?;
    for entry in fs::read_dir(source).map_err(unreadable)? {
        check(deadline, token)?;
        let entry = entry.map_err(unreadable)?;
        let destination = target.join(entry.file_name());
        let kind = entry.file_type().map_err(unreadable)?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &destination, deadline, token)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), destination).map_err(unreadable)?;
        } else if kind.is_symlink() {
            let link = fs::read_link(entry.path()).map_err(unreadable)?;
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(link, destination).map_err(unreadable)?;
            }
            #[cfg(windows)]
            {
                let _ = link;
                fs::copy(
                    fs::canonicalize(entry.path()).map_err(unreadable)?,
                    destination,
                )
                .map_err(unreadable)?;
            }
        }
    }
    Ok(())
}

fn host_target() -> Result<&'static str, SendableError> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        ("linux", "aarch64") => Ok(if cfg!(target_env = "musl") {
            "aarch64-unknown-linux-musl"
        } else {
            "aarch64-unknown-linux-gnu"
        }),
        ("linux", "x86_64") => Ok(if cfg!(target_env = "musl") {
            "x86_64-unknown-linux-musl"
        } else {
            "x86_64-unknown-linux-gnu"
        }),
        _ => {
            Err(RUNTIME_UNAVAILABLE.error("managed Rust is unavailable for this host architecture"))
        }
    }
}
fn check(deadline: Instant, token: &CancellationToken) -> Result<(), SendableError> {
    if token.is_cancelled() {
        return Err(INVOCATION_CANCELED.error("Rust provisioning canceled"));
    }
    if Instant::now() >= deadline {
        return Err(INVOCATION_TIMEOUT.error("Rust provisioning deadline expired"));
    }
    Ok(())
}
fn unreadable(error: std::io::Error) -> SendableError {
    PACKAGE_UNREADABLE.error(error.to_string())
}
