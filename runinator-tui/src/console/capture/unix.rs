//! Process-wide descriptor replacement shared by the console and dashboard.
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};

#[path = "unix/redirect.rs"]
mod redirect;
pub(crate) use redirect::Redirect;

pub(crate) fn install() -> io::Result<(Redirect, File, File)> {
    io::stdout().flush()?;
    io::stderr().flush()?;
    let (source, sink) = pipe()?;
    let screen = duplicate(libc::STDOUT_FILENO)?;
    let redirect = Redirect {
        stdout: duplicate(libc::STDOUT_FILENO)?,
        stderr: duplicate(libc::STDERR_FILENO)?,
    };
    for target in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        if unsafe { libc::dup2(sink.as_raw_fd(), target) } < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok((redirect, screen, source))
}

fn pipe() -> io::Result<(File, File)> {
    let mut ends = [0; 2];
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let (source, sink) = unsafe { (File::from_raw_fd(ends[0]), File::from_raw_fd(ends[1])) };
    set_close_on_exec(source.as_raw_fd())?;
    set_close_on_exec(sink.as_raw_fd())?;
    Ok((source, sink))
}

fn duplicate(fd: RawFd) -> io::Result<File> {
    let copy = unsafe { libc::dup(fd) };
    if copy < 0 {
        return Err(io::Error::last_os_error());
    }
    let copy = unsafe { File::from_raw_fd(copy) };
    set_close_on_exec(copy.as_raw_fd())?;
    Ok(copy)
}

fn set_close_on_exec(fd: RawFd) -> io::Result<()> {
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
