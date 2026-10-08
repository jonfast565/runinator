//! Native process lifecycle helpers shared with other local hosts.

#[cfg(any(unix, windows))]
pub use runinator_platform::process::{
    detach_daemon, is_process_running, send_kill, send_terminate,
};
