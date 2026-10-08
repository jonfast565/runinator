use std::fs::File;
use std::io;

#[path = "unsupported/redirect.rs"]
mod redirect;
pub(crate) use redirect::Redirect;

pub(crate) fn install() -> io::Result<(Redirect, File, File)> {
    Err(io::Error::other(
        "capturing command output needs a terminal this platform can redirect",
    ))
}
