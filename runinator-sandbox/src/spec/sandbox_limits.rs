use std::time::Duration;

use super::DEFAULT_MAX_OUTPUT_BYTES;

/// the envelope a container runs inside.
///
/// every field is an `Option` that means "leave it to the runtime" when `None`, except the two that
/// have no safe unset value: [`Self::timeout`] and [`Self::max_output_bytes`]. an unbounded run and
/// an unbounded log are both ways for one payload to take the worker with it, so neither can be
/// switched off — only widened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxLimits {
    /// wall-clock deadline, enforced by the host.
    pub timeout: Duration,
    pub memory_mb: Option<i64>,
    /// cpu quota in thousandths of a core, so `1000` is one core.
    pub cpu_millis: Option<i64>,
    /// process cap, which is what stops a fork bomb.
    pub pids: Option<i64>,
    /// network access. off by default: most sandboxed code is a pure transformation, and an opt-in
    /// keeps a compromised payload from reaching the cluster it runs in.
    pub network: bool,
    /// mount the container's root filesystem read-only.
    pub read_only_root: bool,
    /// size of the writable `/tmp` mounted when the root is read-only. without it a read-only root
    /// breaks nearly every runtime, since interpreters write scratch files.
    pub tmpfs_mb: Option<i64>,
    /// the uid[:gid] to run as. `None` runs as whatever the image declares, which is usually root.
    pub user: Option<String>,
    /// drop every linux capability.
    pub drop_capabilities: bool,
    /// Curated capabilities for isolated image preparation; invocations leave this empty.
    pub add_capabilities: Vec<String>,
    /// refuse the container any new privileges (setuid binaries cannot elevate).
    pub no_new_privileges: bool,
    /// how much of each stream is kept. output past this is dropped and the truncation reported.
    pub max_output_bytes: usize,
}

impl Default for SandboxLimits {
    /// the hardened envelope: no network, read-only root with a small tmpfs, no capabilities, and
    /// caps on memory, cpu, and processes.
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            memory_mb: Some(512),
            cpu_millis: Some(1000),
            pids: Some(128),
            network: false,
            read_only_root: true,
            tmpfs_mb: Some(64),
            user: Some("65534:65534".to_string()),
            drop_capabilities: true,
            add_capabilities: Vec::new(),
            no_new_privileges: true,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
        }
    }
}

impl SandboxLimits {
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}
