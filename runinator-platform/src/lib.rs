//! Portable shared utilities with opt-in native lifecycle and HTTP execution support.

#[cfg(feature = "native")]
pub mod app_data;
#[cfg(feature = "native")]
pub mod dirutils;
pub mod env;
pub mod error_chain;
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

pub mod bounded_line;
pub mod cancellation_token;
pub mod encoding;
#[cfg(feature = "native")]
pub mod filesystem;
pub mod formatting;
#[cfg(feature = "http")]
pub mod http;
pub mod polling;
#[cfg(feature = "native")]
pub mod process_capture;
#[cfg(feature = "native")]
pub mod process_runner;
pub mod strings;

pub mod plugin_ffi;
