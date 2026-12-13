//! Native daemon detachment, process probes, and termination.

use std::{io, process::Command};

#[cfg(unix)]
use std::process::Stdio;

use crate::errors::SendableError;

#[cfg(unix)]
pub fn detach_daemon(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    // start the daemon in a new session so callers can exit cleanly.
    unsafe {
        command.pre_exec(|| {
            if setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(windows)]
pub fn detach_daemon(_command: &mut Command) {}

#[cfg(unix)]
unsafe extern "C" {
    fn setsid() -> i32;
}

#[cfg(unix)]
pub fn is_process_running(pid: u32) -> bool {
    // kill(2) reads 0 as the caller's process group and a wrapped negative pid as a group or, for
    // -1, every process the caller may signal; none of those names one process.
    if pid == 0 || i32::try_from(pid).is_err() {
        return false;
    }
    match Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) => status.success(),
        Err(_) => false,
    }
}

#[cfg(windows)]
pub fn is_process_running(pid: u32) -> bool {
    match Command::new("tasklist")
        .args(["/FI", &format!("PID eq {}", pid)])
        .output()
    {
        Ok(output) => String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()),
        Err(_) => false,
    }
}

/// requests termination of a running process.
#[cfg(any(unix, windows))]
pub fn send_terminate(pid: u32) -> Result<(), SendableError> {
    signal_process(pid, false)
}

/// forcefully kills a running process.
#[cfg(any(unix, windows))]
pub fn send_kill(pid: u32) -> Result<(), SendableError> {
    signal_process(pid, true)
}

#[cfg(any(unix, windows))]
fn signal_process(pid: u32, force: bool) -> Result<(), SendableError> {
    if !is_process_running(pid) {
        return Ok(());
    }

    #[cfg(unix)]
    let mut command = Command::new("kill");
    #[cfg(unix)]
    {
        if force {
            command.arg("-9");
        }
        command.arg(pid.to_string());
    }

    #[cfg(windows)]
    let mut command = Command::new("taskkill");
    #[cfg(windows)]
    {
        command.args(["/PID", &pid.to_string(), "/T"]);
        if force {
            command.arg("/F");
        }
    }

    let status = command.status()?;
    if status.success() {
        return Ok(());
    }

    let action = if force {
        #[cfg(unix)]
        {
            "SIGKILL"
        }
        #[cfg(windows)]
        {
            "force kill"
        }
    } else {
        "terminate"
    };
    Err(io::Error::other(format!("Failed to {action} PID {pid}")).into())
}

pub fn find_executable(name: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exe_suffix = if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    };
    std::env::split_paths(&path_var).find_map(|dir| {
        let candidate = dir.join(format!("{name}{exe_suffix}"));
        candidate.is_file().then_some(candidate)
    })
}
pub fn tool_available(name: &str) -> bool {
    find_executable(name).is_some()
}

#[cfg(all(test, unix))]
#[path = "process_tests.rs"]
mod tests;
