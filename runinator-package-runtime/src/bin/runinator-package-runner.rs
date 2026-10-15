use runinator_package_runtime::{
    RunnerInvocation,
    errors::{INVALID_REQUEST, INVOCATION_FAILED},
    runner_transfer,
};
use runinator_platform::{
    cancellation_token::CancellationToken, errors::SendableError, filesystem::ConfinedRoot,
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[path = "runner/probes.rs"]
mod probes;
mod runner_lines;
use runner_lines::RunnerLines;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), SendableError> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or_default();
    let argument = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("/runinator/runner.json");
    match mode {
        "probe-network" => probes::network(argument, true),
        "probe-network-allowed" => probes::network(argument, false),
        "probe-pids" => probes::pids(argument),
        "probe-server" => probes::server(),
        "probe-hold" => {
            std::thread::sleep(Duration::from_secs(30));
            Ok(())
        }
        "run" => execute(Path::new(argument)),
        "serve" => serve(),
        "stage" => runner_transfer::import_directory(
            std::io::stdin().lock(),
            &root(argument)?,
            transfer_limits(),
        ),
        "collect" => runner_transfer::export_directory(
            &root(argument)?,
            std::io::stdout().lock(),
            transfer_limits(),
        ),
        "exists" => {
            let exists = file_for_write(argument).is_ok_and(|path| path.exists());
            std::io::stdout().write_all(if exists { b"true" } else { b"false" })?;
            Ok(())
        }
        "read" => {
            let path = file(argument)?;
            let mut input = fs::File::open(path)?;
            std::io::copy(&mut input, &mut std::io::stdout().lock())?;
            Ok(())
        }
        "write" | "append" => {
            let path = file_for_write(argument)?;
            let mut bytes = Vec::new();
            std::io::stdin()
                .lock()
                .take(64 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > 64 * 1024 * 1024 {
                return Err(INVALID_REQUEST.error("runner write exceeds byte budget"));
            }
            if mode == "append" {
                let mut output = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)?;
                output.write_all(&bytes)?;
            } else {
                fs::write(path, bytes)?;
            }
            Ok(())
        }
        _ => Err(INVALID_REQUEST.error("unknown package runner operation")),
    }
}

fn execute(path: &Path) -> Result<(), SendableError> {
    let bytes = runinator_platform::filesystem::read_file_limited(path, 64 * 1024 * 1024)?;
    let invocation: RunnerInvocation =
        serde_json::from_slice(&bytes).map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
    let result = invocation.run(Some(Arc::new(RunnerLines)), CancellationToken::new());
    if let Err(error) = &result {
        let value = serde_json::json!({"protocol":1,"kind":"error",
            "code":error.downcast_ref::<runinator_platform::errors::RuntimeError>().and_then(|error| error.numbered_code()).unwrap_or("FUNC004"),
            "key":error.downcast_ref::<runinator_platform::errors::RuntimeError>().map(|error| error.key()).unwrap_or("packages.invocation_failed"),
            "message":error.to_string()});
        fs::write(
            path.with_file_name("error.json"),
            serde_json::to_vec(&value)?,
        )?;
    }
    result
}

fn serve() -> Result<(), SendableError> {
    let lifetime = std::env::var("RUNINATOR_RUNNER_LIFETIME_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(300);
    let deadline = Instant::now() + Duration::from_secs(lifetime.max(1));
    let directory = Path::new("/runinator");
    while !directory.join("start").exists() {
        if Instant::now() >= deadline {
            return Err(INVOCATION_FAILED.error("runner staging deadline expired"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let result = execute(&directory.join("runner.json"));
    println!(
        "{}",
        serde_json::json!({"runner_protocol":1,"kind":"complete"})
    );
    std::io::stdout().flush()?;
    fs::write(
        directory.join("result.partial"),
        serde_json::to_vec(&serde_json::json!({"protocol":1,"success":result.is_ok()}))?,
    )?;
    fs::rename(
        directory.join("result.partial"),
        directory.join("result.json"),
    )?;
    while !directory.join("finish").exists() {
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    result
}

fn transfer_limits() -> runinator_models::workspaces::WorkspaceLimits {
    runinator_models::workspaces::WorkspaceLimits::default()
}

fn root(value: &str) -> Result<PathBuf, SendableError> {
    if ![
        "/effect",
        "/artifacts",
        "/workspace",
        "/profile",
        "/runinator",
        "/build-context",
    ]
    .contains(&value)
    {
        return Err(INVALID_REQUEST.error("unknown invocation transfer root"));
    }
    Ok(PathBuf::from(value))
}

fn file(value: &str) -> Result<PathBuf, SendableError> {
    for base in [
        "/effect",
        "/artifacts",
        "/workspace",
        "/profile",
        "/runinator",
    ] {
        if let Ok(relative) = Path::new(value).strip_prefix(base) {
            return ConfinedRoot::new(base)?
                .resolve_existing(relative)
                .map_err(Into::into);
        }
    }
    Err(INVALID_REQUEST.error("runner file is outside its invocation roots"))
}

fn file_for_write(value: &str) -> Result<PathBuf, SendableError> {
    for base in ["/effect", "/runinator"] {
        if let Ok(relative) = Path::new(value).strip_prefix(base) {
            return ConfinedRoot::new(base)?
                .resolve_for_write(relative)
                .map_err(Into::into);
        }
    }
    Err(INVALID_REQUEST.error("runner control file is outside its invocation roots"))
}
