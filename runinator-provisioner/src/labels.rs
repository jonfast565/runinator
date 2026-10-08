use std::collections::BTreeMap;

// encode routing labels for RUNINATOR_WORKER_LABELS in deterministic key order.
pub(crate) fn worker_labels_env(labels: &BTreeMap<String, String>) -> String {
    labels
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
