use std::{env, ffi::OsString, path::PathBuf};

pub fn local_path() -> OsString {
    let existing = env::var_os("PATH").unwrap_or_default();
    let mut paths = env::split_paths(&existing).collect::<Vec<_>>();
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        for relative in [".local/bin", ".cargo/bin", ".bun/bin", ".npm-global/bin"] {
            let candidate = home.join(relative);
            if candidate.is_dir() && !paths.contains(&candidate) {
                paths.push(candidate);
            }
        }
    }
    for system in ["/opt/homebrew/bin", "/usr/local/bin"] {
        let candidate = PathBuf::from(system);
        if candidate.is_dir() && !paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    env::join_paths(paths).unwrap_or(existing)
}
