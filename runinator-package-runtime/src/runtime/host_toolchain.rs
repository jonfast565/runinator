use super::{host_process, process_logs::ProcessLogs};
use crate::{
    InvocationRequest,
    errors::{INVALID_REQUEST, PACKAGE_UNREADABLE, RUNTIME_UNAVAILABLE},
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Instant,
};

/// Resolved executables and their immutable preparation identity.
pub(super) struct HostToolchain {
    pub identity: String,
    pub python: Option<PathBuf>,
    pub rust: Option<PathBuf>,
    pub environment: BTreeMap<String, String>,
}

impl HostToolchain {
    pub fn resolve(
        request: &InvocationRequest,
        logs: Arc<ProcessLogs>,
        deadline: Instant,
        token: &CancellationToken,
    ) -> Result<Self, SendableError> {
        let adapter = crate::languages::adapter_for_request(request)?;
        let version = crate::adapter_for(&request.runtime.runtime)
            .map(|(_, version)| version)
            .unwrap_or_default();
        let mut toolchain = Self {
            identity: String::new(),
            python: None,
            rust: None,
            environment: preparation_environment(),
        };
        let mut executables = BTreeSet::new();
        if adapter.family() == "python" {
            let python = python_executable()?;
            let reported = version_of(&python, &["--version"], deadline, token)?;
            let actual = reported.trim().strip_prefix("Python ").ok_or_else(|| {
                RUNTIME_UNAVAILABLE.error("Python interpreter did not report a version")
            })?;
            let requested = if version.is_empty() {
                "3.14.7"
            } else {
                &version
            };
            if actual != requested && !actual.starts_with(&format!("{requested}.")) {
                return Err(RUNTIME_UNAVAILABLE.error(format!(
                    "runtime requests Python {requested}, managed interpreter is {actual}"
                )));
            }
            toolchain.identity.push_str(&reported);
            toolchain.python = Some(python.clone());
            executables.insert(python);
        }
        if adapter.family() == "rust"
            || request
                .runtime
                .prepare
                .iter()
                .flatten()
                .any(|argument| argument.contains("{cargo}"))
        {
            if !version.is_empty() && version != "1.98.1" {
                return Err(RUNTIME_UNAVAILABLE.error("managed host Rust supports pinned version 1.98.1; use a container for other versions"));
            }
            let root = super::rust_toolchain::ensure(
                request.package_path.parent().unwrap_or(Path::new(".")),
                logs,
                deadline,
                token,
            )?;
            let rustc = root.join(format!("bin/rustc{}", std::env::consts::EXE_SUFFIX));
            let cargo = root.join(format!("bin/cargo{}", std::env::consts::EXE_SUFFIX));
            let reported = version_of(&rustc, &["--version"], deadline, token)?;
            if !reported.starts_with("rustc 1.98.1 ") {
                return Err(RUNTIME_UNAVAILABLE.error("managed compiler is not pinned Rust 1.98.1"));
            }
            toolchain
                .environment
                .insert("RUSTC".into(), rustc.to_string_lossy().into_owned());
            toolchain.identity.push_str(&reported);
            toolchain.rust = Some(root);
            executables.extend([rustc, cargo]);
        }
        for argv in request
            .runtime
            .prepare
            .iter()
            .chain(std::iter::once(&request.runtime.command))
        {
            if let Some(executable) = argv.first().filter(|argument| !argument.contains('{')) {
                executables.insert(resolve_executable(executable)?);
            }
        }
        if let Some(settings) = super::foreign_settings(request)? {
            let default =
                crate::foreign_languages::adapter_for(adapter.family())?.default_executable();
            if settings.toolchain.executable != default {
                if matches!(adapter.family(), "python" | "rust") {
                    return Err(RUNTIME_UNAVAILABLE.error("host Python and Rust use managed pinned tools; configure RUNINATOR_PYTHON or RUNINATOR_RUST_TOOLCHAIN for development, or select a container for a custom executable"));
                }
                executables.insert(resolve_executable(&settings.toolchain.executable)?);
            }
        }
        for executable in adapter.preparation_executables() {
            executables.insert(resolve_executable(executable)?);
        }
        if adapter.preparation_executables().contains(&"pkg-config") {
            let package_config = resolve_executable("pkg-config")?;
            toolchain.identity.push_str(&version_of(
                &package_config,
                &["--modversion", "json-c"],
                deadline,
                token,
            )?);
        }
        if request.runtime.command.is_empty() && !matches!(adapter.family(), "python" | "rust") {
            let executable = if adapter.family() == "node" {
                "node"
            } else {
                crate::foreign_languages::adapter_for(adapter.family())?.default_executable()
            };
            executables.insert(resolve_executable(executable)?);
        }
        if request.runtime.command.is_empty()
            && !matches!(adapter.family(), "python" | "rust" | "command")
        {
            let executable = if adapter.family() == "node" {
                resolve_executable("node")?
            } else {
                resolve_executable(
                    crate::foreign_languages::adapter_for(adapter.family())?.default_executable(),
                )?
            };
            let arguments: &[&str] = match adapter.family() {
                "go" => &["version"],
                "haskell" => &["--numeric-version"],
                "ocaml" => &["ocamlopt", "-version"],
                "perl" => &["-v"],
                "csharp" | "fsharp" | "vbnet" => &["--info"],
                "erlang" => &[],
                _ => &["--version"],
            };
            if !arguments.is_empty() {
                toolchain
                    .identity
                    .push_str(&version_of(&executable, arguments, deadline, token)?);
            }
        }
        if toolchain.rust.is_some() {
            let linker=resolve_executable(if cfg!(windows) { "cl" } else { "cc" }).map_err(|_| RUNTIME_UNAVAILABLE.error("native Rust compilation requires platform C build tools and a linker (MSVC on Windows, command-line tools on macOS, cc on Linux)"))?;
            if !cfg!(windows) {
                toolchain
                    .identity
                    .push_str(&version_of(&linker, &["--version"], deadline, token)?);
            }
            executables.insert(linker);
        }
        for executable in executables {
            let digest = runinator_hash::sha256_reader_bounded(
                &mut fs::File::open(&executable).map_err(unreadable)?,
                256 * 1024 * 1024,
            )
            .map_err(unreadable)?
            .ok_or_else(|| {
                RUNTIME_UNAVAILABLE.error("toolchain executable exceeds its byte budget")
            })?;
            toolchain
                .identity
                .push_str(&format!("{}:{digest:?};", executable.display()));
        }
        Ok(toolchain)
    }

    pub fn expand(
        &self,
        argv: &[String],
        package: &Path,
        environment: &Path,
        handler: &str,
    ) -> Vec<String> {
        argv.iter()
            .map(|argument| {
                let mut argument = argument
                    .replace("{package}", &package.to_string_lossy())
                    .replace("{environment}", &environment.to_string_lossy())
                    .replace("{handler}", handler)
                    .replace("{exe_suffix}", std::env::consts::EXE_SUFFIX);
                if let Some(python) = &self.python {
                    argument = argument
                        .replace("{python}", &python.to_string_lossy())
                        .replace(
                            "{python_env}",
                            &environment_python(environment).to_string_lossy(),
                        );
                }
                if let Some(rust) = &self.rust {
                    argument = argument.replace(
                        "{cargo}",
                        &rust
                            .join(format!("bin/cargo{}", std::env::consts::EXE_SUFFIX))
                            .to_string_lossy(),
                    );
                }
                argument
            })
            .collect()
    }

    pub fn configure(&self, command: &mut Command) {
        command
            .env_clear()
            .envs(&self.environment)
            .env("PYTHONDONTWRITEBYTECODE", "1");
    }

    pub fn default_executable(&self, command: &mut [String]) {
        if let Some(rust) = &self.rust
            && let Some(executable) = command.first_mut()
            && matches!(executable.as_str(), "rustc" | "cargo")
        {
            *executable = rust
                .join(format!("bin/{executable}{}", std::env::consts::EXE_SUFFIX))
                .to_string_lossy()
                .into_owned();
        }
    }
}

pub(super) fn preparation_environment() -> BTreeMap<String, String> {
    [
        "PATH",
        "SystemRoot",
        "WINDIR",
        "COMSPEC",
        "PATHEXT",
        "TMPDIR",
        "TMP",
        "TEMP",
        "LANG",
        "LC_ALL",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
    ]
    .into_iter()
    .filter_map(|name| {
        std::env::var(name)
            .ok()
            .map(|value| (name.to_string(), value))
    })
    .collect()
}

pub(super) fn python_executable() -> Result<PathBuf, SendableError> {
    if let Some(python) = runinator_platform::env::non_empty("RUNINATOR_PYTHON") {
        return resolve_executable(&python);
    }
    let executable = std::env::current_exe().map_err(unreadable)?;
    let parent = executable
        .parent()
        .ok_or_else(|| RUNTIME_UNAVAILABLE.error("executable has no runtime directory"))?;
    let relative = if cfg!(windows) {
        "python/python.exe"
    } else {
        "python/bin/python3"
    };
    let bundled = parent.join(relative);
    if bundled.is_file() {
        return Ok(bundled);
    }
    #[cfg(target_os = "macos")]
    {
        let bundled = parent.join("../Resources").join(relative);
        if bundled.is_file() {
            return Ok(bundled);
        }
    }
    Err(RUNTIME_UNAVAILABLE.error("managed Python interpreter is missing; stage the release runtime or explicitly set RUNINATOR_PYTHON for development"))
}

pub(super) fn environment_python(environment: &Path) -> PathBuf {
    environment.join(if cfg!(windows) {
        "venv/Scripts/python.exe"
    } else {
        "venv/bin/python"
    })
}

fn version_of(
    executable: &Path,
    arguments: &[&str],
    deadline: Instant,
    token: &CancellationToken,
) -> Result<String, SendableError> {
    use std::{
        collections::VecDeque,
        sync::{Mutex, atomic::AtomicBool},
    };
    let logs = Arc::new(ProcessLogs {
        sink: None,
        tail: Mutex::new(VecDeque::new()),
        capture: Mutex::new(Some((String::new(), String::new()))),
        truncated: AtomicBool::new(false),
    });
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .env_clear()
        .envs(preparation_environment());
    host_process::run(&mut command, logs.clone(), deadline, token)?;
    let capture = logs
        .capture
        .lock()
        .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
    let (stdout, stderr) = capture
        .as_ref()
        .ok_or_else(|| INVALID_REQUEST.error("version probe did not capture output"))?;
    Ok(if stdout.trim().is_empty() {
        stderr.clone()
    } else {
        stdout.clone()
    })
}

fn resolve_executable(executable: &str) -> Result<PathBuf, SendableError> {
    let path = Path::new(executable);
    if path.is_file() {
        return fs::canonicalize(path).map_err(unreadable);
    }
    if path.components().count() != 1 {
        return Err(
            RUNTIME_UNAVAILABLE.error(format!("toolchain executable {executable} is missing"))
        );
    }
    let extensions = if cfg!(windows) {
        vec!["", ".exe", ".cmd", ".bat"]
    } else {
        vec![""]
    };
    for directory in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        for extension in &extensions {
            let candidate = directory.join(format!("{executable}{extension}"));
            if candidate.is_file() {
                return fs::canonicalize(candidate).map_err(unreadable);
            }
        }
    }
    Err(RUNTIME_UNAVAILABLE.error(format!("toolchain executable {executable} is missing")))
}
fn unreadable(error: std::io::Error) -> SendableError {
    PACKAGE_UNREADABLE.error(error.to_string())
}
