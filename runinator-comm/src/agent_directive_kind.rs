use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentDirectiveKind {
    Diagnostics,
    TailLogs {
        lines: usize,
    },
    ListSandbox {
        path: String,
    },
    FetchFile {
        path: String,
        max_bytes: u64,
    },
    /// Idempotently remove one opaque workspace key beneath the worker's configured workspace
    /// root. The control plane never receives or constructs a host filesystem path.
    CleanupWorkspace {
        workspace_id: Uuid,
        local_key: String,
    },
    SetLabels {
        labels: std::collections::BTreeMap<String, String>,
    },
    SetConcurrency {
        max_concurrent_actions: usize,
    },
    SetLogLevel {
        level: String,
    },
    RepublishProviders,
    Drain,
    Undrain,
    Restart,
    RotateCredential,
    /// forward-compatible catch-all: older agents can report unsupported instead of rejecting the
    /// entire command envelope during deserialization.
    #[serde(other)]
    Unknown,
}
