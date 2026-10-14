use runinator_package_runtime::errors::INVALID_REQUEST;
use runinator_platform::errors::SendableError;
use std::{
    net::{SocketAddr, TcpListener, TcpStream},
    process::{Command, Stdio},
    time::Duration,
};

pub fn network(address: &str, denied: bool) -> Result<(), SendableError> {
    let address: SocketAddr = address.parse().map_err(|error| {
        INVALID_REQUEST.error(format!("invalid network probe address: {error}"))
    })?;
    match TcpStream::connect_timeout(&address, Duration::from_secs(1)) {
        Ok(_) if !denied => Ok(()),
        Ok(_) => Err(INVALID_REQUEST.error("network-denied executor still has egress")),
        Err(error)
            if denied
                && matches!(
                    error.kind(),
                    std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::PermissionDenied
                        | std::io::ErrorKind::NetworkUnreachable
                ) =>
        {
            Ok(())
        }
        Err(error) => Err(INVALID_REQUEST.error(format!(
            "network probe did not establish the required policy: {error}"
        ))),
    }
}
pub fn server() -> Result<(), SendableError> {
    let listener = TcpListener::bind("[::]:8080").or_else(|_| TcpListener::bind("0.0.0.0:8080"))?;
    for connection in listener.incoming() {
        drop(connection?);
    }
    Ok(())
}
pub fn pids(value: &str) -> Result<(), SendableError> {
    let cap: usize = value
        .parse()
        .map_err(|error| INVALID_REQUEST.error(format!("invalid PID probe cap: {error}")))?;
    if cap == 0 || cap > 4096 {
        return Err(INVALID_REQUEST.error("PID probe cap must be between 1 and 4096"));
    }
    let executable = std::env::current_exe()?;
    let mut children = Vec::new();
    let mut limited = false;
    for _ in 0..=cap {
        match Command::new(&executable)
            .arg("probe-hold")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => children.push(child),
            Err(error) if error.raw_os_error() == Some(11) => {
                limited = true;
                break;
            }
            Err(_) => break,
        }
    }
    for child in &mut children {
        let _ = child.kill();
        let _ = child.wait();
    }
    if !limited {
        return Err(INVALID_REQUEST.error("executor PID cap was not enforced by the node"));
    }
    Ok(())
}
