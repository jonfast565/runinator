//! durable VM journal transition projection tests.

use runinator_models::workflow_vm::{
    WORKFLOW_JOURNAL_VERSION, WorkflowJournalEntry, WorkflowJournalRecord,
};
use uuid::Uuid;

use super::*;

fn entered_node(
    id: u128,
    workflow_run_id: Uuid,
    continuation_id: Uuid,
    sequence: u64,
    node_id: &str,
    created_at: i64,
) -> WorkflowJournalRecord {
    WorkflowJournalRecord {
        version: WORKFLOW_JOURNAL_VERSION,
        id: Uuid::from_u128(id),
        workflow_run_id,
        sequence,
        continuation_id: Some(continuation_id),
        effect_id: None,
        timeline_category: Default::default(),
        entry: WorkflowJournalEntry::NodeEntered {
            continuation_id,
            node_id: node_id.to_owned(),
        },
        created_at,
    }
}

#[test]
fn transition_projection_keeps_parallel_continuations_separate() {
    let workflow_run_id = Uuid::from_u128(100);
    let primary = Uuid::from_u128(101);
    let branch = Uuid::from_u128(102);
    let records = vec![
        entered_node(1, workflow_run_id, primary, 1, "start", 10),
        entered_node(2, workflow_run_id, branch, 2, "side", 11),
        entered_node(3, workflow_run_id, primary, 3, "finish", 12),
    ];

    let transitions = journal_transitions(records.clone());
    assert_eq!(transitions.len(), 3);
    assert_eq!(transitions[0].from_node, None);
    assert_eq!(transitions[1].from_node, None);
    assert_eq!(transitions[2].from_node.as_deref(), Some("start"));
    assert_eq!(transitions[2].to_node, "finish");

    let stats = node_transition_stats(records, "start");
    assert_eq!(stats.len(), 1);
    assert_eq!(stats[0].to_node, "finish");
    assert_eq!(stats[0].count, 1);
    assert_eq!(stats[0].last_at.timestamp(), 12);
}
