//! bounded remote-log formatting helpers.

use super::*;

#[test]
fn formatted_levels_map_to_the_shared_severity_names() {
    assert_eq!(
        level_and_target("2026-01-01 ERROR worker: failed", "runtime"),
        ("error", "worker".to_string())
    );
    assert_eq!(
        level_and_target("2026-01-01 WARN worker: slow", "runtime"),
        ("warn", "worker".to_string())
    );
    assert_eq!(
        level_and_target("ordinary event", "runtime"),
        ("info", "runtime".to_string())
    );
}

fn record(message: String) -> RuntimeLogRecord {
    serde_json::from_value(serde_json::json!({
        "source": "test", "level": "info", "target": "test", "message": message
    }))
    .unwrap()
}

#[test]
fn batching_keeps_overflow_pending_and_accounted_until_the_next_batch() {
    let (sender, receiver) = mpsc::sync_channel(4);
    let first = record("a".repeat(BATCH_BYTES - 1));
    let overflow = record("é".to_string());
    let overflow_id = overflow.event_id;
    sender.send(overflow).unwrap();
    sender.send(record("b".to_string())).unwrap();
    let queued_bytes = AtomicUsize::new(BATCH_BYTES + 2);
    let mut pending = None;

    let batch = collect_batch(first, &receiver, &mut pending, &queued_bytes);
    assert_eq!(batch.len(), 1);
    assert_eq!(pending.as_ref().unwrap().event_id, overflow_id);
    assert_eq!(queued_bytes.load(Ordering::Relaxed), 3);

    let batch = collect_batch(
        pending.take().unwrap(),
        &receiver,
        &mut pending,
        &queued_bytes,
    );
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].event_id, overflow_id);
    assert_eq!(batch[1].message, "b");
    assert!(pending.is_none());
    assert_eq!(queued_bytes.load(Ordering::Relaxed), 0);
}

#[test]
fn batching_stops_at_record_limit_without_dequeuing_the_next_record() {
    let (sender, receiver) = mpsc::sync_channel(BATCH_LIMIT);
    for _ in 0..BATCH_LIMIT {
        sender.send(record("a".to_string())).unwrap();
    }
    let queued_bytes = AtomicUsize::new(BATCH_LIMIT + 1);
    let mut pending = None;
    let batch = collect_batch(
        record("a".to_string()),
        &receiver,
        &mut pending,
        &queued_bytes,
    );
    assert_eq!(batch.len(), BATCH_LIMIT);
    assert!(pending.is_none());
    assert_eq!(queued_bytes.load(Ordering::Relaxed), 1);
    assert!(receiver.try_recv().is_ok());
}

#[test]
fn batching_accepts_an_oversized_first_record_without_dequeuing_more() {
    let (sender, receiver) = mpsc::sync_channel(1);
    sender.send(record("b".to_string())).unwrap();
    let queued_bytes = AtomicUsize::new(BATCH_BYTES + 2);
    let mut pending = None;
    let batch = collect_batch(
        record("a".repeat(BATCH_BYTES + 1)),
        &receiver,
        &mut pending,
        &queued_bytes,
    );
    assert_eq!(batch.len(), 1);
    assert!(pending.is_none());
    assert_eq!(queued_bytes.load(Ordering::Relaxed), 1);
    assert!(receiver.try_recv().is_ok());
}
