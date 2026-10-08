// metadata keys owned by lowering and excluded from portable authored metadata.
pub(crate) const OWNED_METADATA_KEYS: &[&str] = &[
    "workspace",
    "rexrap",
    "triggers",
    "notifications",
    "concurrency",
    "watches",
    "interrupts",
    "correlation",
    "ingress",
    "functions",
    "artifact_refs",
    "managed_by",
    "namespace",
    "function",
];
