//! Freshness of local host and supervisor snapshots.

pub(crate) fn warning(pid: u32, updated_at: &str) -> Option<String> {
    if pid == 0 || !runinator_platform::process::is_process_running(pid) {
        return Some(format!(
            "host PID {pid} is not running; showing last snapshot"
        ));
    }
    let Ok(updated) = chrono::DateTime::parse_from_rfc3339(updated_at) else {
        return Some("snapshot timestamp is invalid; freshness unavailable".into());
    };
    let age = chrono::Utc::now().signed_duration_since(updated);
    if age > chrono::Duration::seconds(6) {
        return Some(format!(
            "snapshot is stale ({}s old); showing last snapshot",
            age.num_seconds()
        ));
    }
    if age < chrono::Duration::seconds(-6) {
        return Some("snapshot timestamp is in the future; freshness unavailable".into());
    }
    None
}

#[cfg(test)]
#[path = "snapshot_freshness_tests.rs"]
mod tests;
