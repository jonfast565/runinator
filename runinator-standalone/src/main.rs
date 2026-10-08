mod config;
mod dashboard;
mod host;
mod provisioner;
mod runtime_factory;
mod state;
mod status;

use std::{
    fs,
    io::{self},
    path::Path,
    process::{Command as ProcessCommand, Stdio},
    time::{Duration, Instant},
};

use clap::Parser;
use config::{Cli, Command, StandaloneConfig};
use state::StateTracker;

type DynError = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), DynError> {
    let raw_args = std::env::args().collect::<Vec<_>>();
    if raw_args.get(1).is_some_and(|arg| {
        matches!(
            arg.as_str(),
            "--child-metadata"
                | "--child-handle"
                | "--child-poll"
                | "--child-validate"
                | "--poll-once"
        )
    }) {
        let runtime = tokio::runtime::Runtime::new()?;
        runtime
            .block_on(runinator_adapter_host::run_child_command(&raw_args))
            .map_err(|error| io::Error::other(error.to_string()))?;
        return Ok(());
    }
    let cli = Cli::parse();
    if matches!(cli.command, Command::Tui) {
        return run_operations(&cli);
    }
    let config = cli.resolved_config()?;
    match cli.command {
        command @ Command::Start { .. } => {
            if command.runs_foreground() {
                run_server(config, command.tui_requested())
            } else {
                start_daemon(&config)
            }
        }
        Command::Stop => stop(&config),
        command @ Command::Restart { .. } => {
            stop(&config)?;
            if command.runs_foreground() {
                run_server(config, command.tui_requested())
            } else {
                start_daemon(&config)
            }
        }
        Command::Status { watch, json } => status::show(&config, watch, json),
        Command::Logs {
            component,
            lines,
            watch,
        } => show_logs(&config, component.as_deref(), lines, watch),
        Command::Tui => unreachable!("handled before runtime configuration"),
        Command::Serve => run_server(config, false),
    }
}

fn run_operations(cli: &Cli) -> Result<(), DynError> {
    let state_dir = cli.resolved_state_dir()?;
    let local_url = state_dir
        .join("dashboard.json")
        .exists()
        .then(|| format!("http://127.0.0.1:{}/", cli.api_port));
    let server = match &cli.api_base_url {
        Some(server) => server.clone(),
        None => runinator_tui::operations::select_server(local_url.as_deref())?,
    };
    let client = runinator_api::AsyncApiClient::with_credentials(
        runinator_api::StaticLocator::new(server.clone()),
        cli.api_key.clone(),
    )?;
    let dashboard_path = state_dir.join("dashboard.json");
    let local_attachment = local_url.as_ref().is_some_and(|url| url == &server);
    if local_attachment {
        tokio::runtime::Runtime::new()?.block_on(
            runinator_tui::operations::run_with_local_snapshot(client, server, dashboard_path),
        )
    } else {
        tokio::runtime::Runtime::new()?.block_on(runinator_tui::operations::run(client, server))
    }
}

fn run_server(config: StandaloneConfig, tui: bool) -> Result<(), DynError> {
    host::configure_environment(&config)?;
    let tui = runinator_tui::prepare(tui);
    tokio::runtime::Runtime::new()?.block_on(serve(config, tui))
}

fn start_daemon(config: &StandaloneConfig) -> Result<(), DynError> {
    fs::create_dir_all(&config.state_dir)?;
    let pid_path = config.state_dir.join("standalone.pid");
    if let Some(pid) = read_pid(&pid_path)?
        && runinator_platform::process::is_process_running(pid)
    {
        println!("Runinator standalone is already running (PID {pid}).");
        return Ok(());
    }
    remove_if_exists(&config.state_dir.join("stop"))?;
    let config_path = config.state_dir.join("config.json");
    fs::write(&config_path, serde_json::to_vec_pretty(config)?)?;
    let log_path = config.state_dir.join("standalone.log");
    let stdout = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)?;
    let stderr = stdout.try_clone()?;
    let mut child = ProcessCommand::new(std::env::current_exe()?);
    runinator_platform::process::detach_daemon(&mut child);
    child
        .arg("--config-json")
        .arg(config_path)
        .arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    let spawned = child.spawn()?;
    let launcher_pid = spawned.id();
    drop(spawned);
    if !wait_for(
        || read_pid(&pid_path).ok().flatten().is_some(),
        Duration::from_secs(8),
    ) {
        return Err(io::Error::other(format!(
            "standalone did not start; check {}",
            log_path.display()
        ))
        .into());
    }
    println!(
        "Runinator standalone started (launcher PID {launcher_pid}). Logs: {}",
        log_path.display()
    );
    Ok(())
}

async fn serve(config: StandaloneConfig, tui: bool) -> Result<(), DynError> {
    fs::create_dir_all(&config.state_dir)?;
    let pid_path = config.state_dir.join("standalone.pid");
    if let Some(pid) = read_pid(&pid_path)?
        && pid != std::process::id()
        && runinator_platform::process::is_process_running(pid)
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("standalone is already running with PID {pid}"),
        )
        .into());
    }
    fs::write(&pid_path, format!("{}\n", std::process::id()))?;
    remove_if_exists(&config.state_dir.join("stop"))?;
    let process =
        runinator_observability::startup::ProcessResources::start("Runinator Standalone")?;
    tracing::info!(
        requested_profile = %config.profile,
        database = %config.database,
        state_dir = %config.state_dir.display(),
        api_port = config.api_port,
        broker_port = config.broker_port,
        blob_port = config.blob_port,
        adapter_port = config.adapter_port,
        workers = config.workers,
        engines = config.engines,
        wakers = config.wakers,
        desktop_agent = config.desktop_agent,
        "standalone startup configuration"
    );
    let tracker = StateTracker::new();
    let dashboard = tui.then(|| dashboard::start(&config, process.shutdown().clone()));
    let result = host::run(config.clone(), tracker, process.shutdown().clone()).await;
    process.shutdown().trigger();
    if let Some(dashboard) = dashboard {
        let _ = dashboard.join();
    }
    remove_if_exists(&pid_path)?;
    remove_if_exists(&config.state_dir.join("stop"))?;
    result.map_err(|error| error as DynError)
}

fn stop(config: &StandaloneConfig) -> Result<(), DynError> {
    let pid_path = config.state_dir.join("standalone.pid");
    let Some(pid) = read_pid(&pid_path)? else {
        println!("Runinator standalone is not running.");
        return Ok(());
    };
    fs::create_dir_all(&config.state_dir)?;
    fs::write(config.state_dir.join("stop"), b"stop\n")?;
    if wait_for(
        || !runinator_platform::process::is_process_running(pid),
        Duration::from_secs(20),
    ) {
        remove_if_exists(&pid_path)?;
        println!("Runinator standalone stopped.");
        return Ok(());
    }
    eprintln!("Graceful shutdown timed out. Attempting forced termination...");
    runinator_platform::process::send_terminate(pid)?;
    if !wait_for(
        || !runinator_platform::process::is_process_running(pid),
        Duration::from_secs(2),
    ) {
        runinator_platform::process::send_kill(pid)?;
    }
    remove_if_exists(&pid_path)?;
    Ok(())
}

fn show_logs(
    config: &StandaloneConfig,
    component: Option<&str>,
    lines: usize,
    watch: bool,
) -> Result<(), DynError> {
    let path = config.state_dir.join("standalone.log");
    let mut shown = 0usize;
    let mut previous_data = String::new();
    loop {
        let data = fs::read_to_string(&path).unwrap_or_default();
        let matching = data
            .lines()
            .filter(|line| component.is_none_or(|value| line.contains(value)))
            .collect::<Vec<_>>();
        let start = log_follow_start(&previous_data, &data, shown, matching.len(), lines);
        for line in matching.iter().skip(start) {
            println!("{line}");
        }
        shown = matching.len();
        previous_data = data;
        if !watch {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn log_follow_start(
    previous: &str,
    current: &str,
    shown: usize,
    matching: usize,
    lines: usize,
) -> usize {
    let tail = matching.saturating_sub(lines);
    if current.starts_with(previous) {
        shown.max(tail)
    } else {
        tail
    }
}

#[cfg(test)]
#[path = "log_follow_tests.rs"]
mod log_follow_tests;

fn read_pid(path: &Path) -> Result<Option<u32>, DynError> {
    if !path.exists() {
        return Ok(None);
    }
    Ok(fs::read_to_string(path)?.trim().parse().ok())
}

fn remove_if_exists(path: &Path) -> Result<(), DynError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn wait_for(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if predicate() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}
