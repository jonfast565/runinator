//! per-os naming conventions for host builds.

/// appends the platform executable suffix (`.exe` on windows, none elsewhere) to a binary name.
pub fn executable_name(name: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}
