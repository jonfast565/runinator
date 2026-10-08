//! subprocess helpers with no shell dependency: every call goes straight through
//! `std::process::Command`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

/// runs `program args...` in `cwd` with inherited stdio, failing if the exit code is non-zero.
pub fn run(program: &str, args: &[&str], cwd: &Path) -> Result<()> {
    run_with_env(program, args, cwd, &[])
}

/// like [`run`], additionally setting `envs` on the child process.
pub fn run_with_env(program: &str, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> Result<()> {
    println!(
        ">> {}",
        runinator_platform::strings::command_text(program, args)
    );
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .envs(envs.iter().copied())
        .status()
        .with_context(|| {
            format!(
                "failed to spawn '{}'",
                runinator_platform::strings::command_text(program, args)
            )
        })?;

    if !status.success() {
        bail!(
            "command '{}' failed with {status}",
            runinator_platform::strings::command_text(program, args)
        );
    }
    Ok(())
}

/// runs `program args...` in `cwd`, capturing and returning stdout. fails on a non-zero exit code.
pub fn capture(program: &str, args: &[&str], cwd: &Path) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .with_context(|| {
            format!(
                "failed to spawn '{}'",
                runinator_platform::strings::command_text(program, args)
            )
        })?;

    if !output.status.success() {
        bail!(
            "command '{}' failed with {}: {}",
            runinator_platform::strings::command_text(program, args),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// runs `program args...` in `cwd`, capturing stdout but ignoring a non-zero exit code (mirrors
/// call sites that only care whether any matching output came back, e.g. `kubectl get ... || true`).
pub fn capture_allow_failure(program: &str, args: &[&str], cwd: &Path) -> String {
    Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

/// runs `program args...` in `cwd`, writing `stdin_data` to the child's stdin. used for
/// `kubectl apply/delete -f -` against a filtered/rendered manifest instead of a file path.
pub fn run_with_stdin(program: &str, args: &[&str], cwd: &Path, stdin_data: &str) -> Result<()> {
    println!(
        ">> {}  (piped via stdin)",
        runinator_platform::strings::command_text(program, args)
    );
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .spawn()
        .with_context(|| {
            format!(
                "failed to spawn '{}'",
                runinator_platform::strings::command_text(program, args)
            )
        })?;

    child
        .stdin
        .take()
        .expect("child stdin was piped")
        .write_all(stdin_data.as_bytes())?;

    let status = child.wait()?;
    if !status.success() {
        bail!(
            "command '{}' failed with {status}",
            runinator_platform::strings::command_text(program, args)
        );
    }
    Ok(())
}

/// runs `f`, logging (but not propagating) any error. for best-effort cleanup and diagnostic steps
/// that must not fail the surrounding command.
pub fn warn_on_err(context: &str, f: impl FnOnce() -> Result<()>) {
    if let Err(err) = f() {
        eprintln!("warning: {context}: {err:#}");
    }
}

pub fn require_tool(name: &str) -> Result<()> {
    if runinator_platform::process::tool_available(name) {
        Ok(())
    } else {
        bail!("required tool '{name}' was not found on PATH")
    }
}
