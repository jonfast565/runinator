//! Filesystem, process-lifecycle, shell, and FFI support shared by binaries and plugins.

#[cfg(feature = "native")]
pub mod app_data;
#[cfg(feature = "native")]
pub mod dirutils;
pub mod env;
pub mod errors;
#[cfg(feature = "native")]
pub mod ffiutils;
#[cfg(feature = "runtime")]
pub mod liveness;
#[cfg(feature = "native")]
pub mod process;
#[cfg(feature = "native")]
pub mod shell;
#[cfg(feature = "runtime")]
pub mod startup;
pub mod time;

pub mod validation;

pub mod cancellation_token;
pub mod encoding;
pub mod polling;
pub mod strings;
