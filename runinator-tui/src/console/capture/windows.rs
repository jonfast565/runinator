//! Moving the standard streams with `SetStdHandle`.
//!
//! `println!` here does not travel through descriptor 1, but it does call
//! `GetStdHandle(STD_OUTPUT_HANDLE)` on *every* write rather than caching what it gets back
//! (`sys::stdio::windows`), so `SetStdHandle` moves the whole process's output the way `dup2` does
//! on unix — a dependency's `println!` included.
//!
//! what makes this safe to do under a running interface is that crossterm does not use the std
//! handles at all: `crossterm_winapi::Handle::current_out_handle` opens `CONOUT$` by name with
//! `CreateFileW`, and `current_in_handle` opens `CONIN$`. the terminal size, raw mode, the
//! alternate screen, cursor visibility, and the event source all resolve through those, so none of
//! them can see the redirection. this module opens `CONOUT$` the same way for the same reason: a
//! duplicate of the original stdout would be the *old* screen buffer the moment anything switched
//! buffers, where `CONOUT$` always names the active one.
//!
//! the console's output code page is the one other thing that has to be arranged. the interface
//! draws through a `File`, which reaches the console as raw bytes — unlike rust's own `Stdout`,
//! which converts to utf-16 first — so the box drawing and the `·` in the status line need the
//! console reading those bytes as utf-8, which most windows consoles do not do by default.

use std::fs::File;
use std::io::{self, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};

use windows_sys::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Globalization::CP_UTF8;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Console::{
    GetConsoleOutputCP, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE, STD_OUTPUT_HANDLE,
    SetConsoleOutputCP, SetStdHandle,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// the win32 `BOOL` a failed call returns.
const FAILED: i32 = 0;

#[path = "windows/redirect.rs"]
mod redirect;
pub(crate) use redirect::Redirect;

pub(crate) fn install() -> io::Result<(Redirect, File, File)> {
    io::stdout().flush()?;
    io::stderr().flush()?;
    let stdout = std_handle(STD_OUTPUT_HANDLE)?;
    let stderr = std_handle(STD_ERROR_HANDLE)?;
    let screen = console_screen().or_else(|_| duplicate(stdout))?;
    let (source, sink) = pipe()?;
    let handle = sink.as_raw_handle() as HANDLE;
    let redirect = Redirect {
        stdout,
        stderr,
        write: Some(sink),
        code_page: utf8_output(),
    };
    for stream in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        if unsafe { SetStdHandle(stream, handle) } == FAILED {
            return Err(io::Error::last_os_error());
        }
    }
    Ok((redirect, screen, source))
}

/// the handle one of the standard streams currently points at.
fn std_handle(stream: STD_HANDLE) -> io::Result<HANDLE> {
    let handle = unsafe { GetStdHandle(stream) };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::other(
            "this process has no standard output to redirect",
        ));
    }
    Ok(handle)
}

/// the active console screen buffer, by name.
///
/// `CONOUT$` rather than a duplicate of stdout on purpose: it is the handle crossterm resolves for
/// its own calls, and it always names whichever buffer is active rather than whichever one was
/// active when the console started.
///
/// a process with no console at all has no `CONOUT$` to open, and `install` falls back to a
/// duplicate of stdout — the unix arrangement exactly. deciding whether what is there is a usable
/// terminal is `console.rs`'s job, and it makes that call with `is_terminal` before it ever gets
/// here; a second opinion in this module could only disagree with it.
fn console_screen() -> io::Result<File> {
    let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::other(format!(
            "cannot open the console to draw on: {}",
            io::Error::last_os_error()
        )));
    }
    Ok(unsafe { File::from_raw_handle(handle as _) })
}

/// put the console into utf-8 for the duration, returning what it was if it had to change.
///
/// a console that refuses is not a reason to give up and fall back to the plain prompt: the
/// interface is still drawable, and what suffers is the handful of non-ascii characters in it.
fn utf8_output() -> Option<u32> {
    let current = unsafe { GetConsoleOutputCP() };
    if current == CP_UTF8 {
        return None;
    }
    match unsafe { SetConsoleOutputCP(CP_UTF8) } {
        FAILED => None,
        _ => Some(current),
    }
}

fn pipe() -> io::Result<(File, File)> {
    let mut read: HANDLE = std::ptr::null_mut();
    let mut write: HANDLE = std::ptr::null_mut();
    // no security attributes, so neither end is inheritable. nothing in ctl spawns a child process;
    // one that did would keep its output on the real terminal rather than in the pane, where the
    // unix half would have captured it.
    if unsafe { CreatePipe(&mut read, &mut write, std::ptr::null(), 0) } == FAILED {
        return Err(io::Error::other(format!(
            "cannot open an output pipe: {}",
            io::Error::last_os_error()
        )));
    }
    Ok(unsafe {
        (
            File::from_raw_handle(read as _),
            File::from_raw_handle(write as _),
        )
    })
}

/// an owned duplicate of `handle`, for the fallback when there is no console to name.
fn duplicate(handle: HANDLE) -> io::Result<File> {
    let process = unsafe { GetCurrentProcess() };
    let mut copy: HANDLE = std::ptr::null_mut();
    let made = unsafe {
        DuplicateHandle(
            process,
            handle,
            process,
            &mut copy,
            0,
            FAILED,
            DUPLICATE_SAME_ACCESS,
        )
    };
    if made == FAILED {
        return Err(io::Error::other(format!(
            "cannot duplicate the terminal: {}",
            io::Error::last_os_error()
        )));
    }
    Ok(unsafe { File::from_raw_handle(copy as _) })
}
