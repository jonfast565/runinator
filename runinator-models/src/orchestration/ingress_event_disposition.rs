use super::*;

/// Durable outcome of one provider-neutral ingress event.  The value is returned unchanged for
/// retries carrying the same `(source, event_id)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngressEventDisposition {
    Started,
    Recorded,
    Queued,
    InterruptRequested,
    Requeued,
    Rejected,
}
