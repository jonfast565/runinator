//! Native daemon detachment, process probes, and termination.

use std::{
    io,
    process::{Command, Stdio},
};

use runinator_models::errors::SendableError;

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
