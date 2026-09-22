//! Frozen topology and durable timing projections.
use super::*;

fn workflow_run(snapshot: bool) -> WorkflowRun {
    let mut value = serde_json::json!({
        "id": "00000000-0000-0000-0000-000000000001",
        "workflow_id": "00000000-0000-0000-0000-000000000002",
        "status": "running", "parameters": {}, "created_at": "2026-01-01T00:00:00Z"
    });
    if snapshot {
        value["workflow_snapshot"] = serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000002", "name": "branch-cycle",
            "definition": {"start": "start", "nodes": [
                {"id":"start", "kind":"start", "transitions":{"branches":[{"when": {}, "target":{"$node":"left"}}, {"when": {}, "target":{"$node":"right"}}]}},
                {"id":"left", "kind":"action", "transitions":{"next":{"$node":"start"}}},
                {"id":"right", "kind":"end"}
            ]}
        });
    }
    serde_json::from_value(value).expect("workflow fixture")
}

fn entered(node: &str, sequence: u64) -> WorkflowJournalRecord {
    serde_json::from_value(serde_json::json!({
        "version": 1, "id": uuid::Uuid::now_v7(),
        "workflow_run_id": "00000000-0000-0000-0000-000000000001",
        "sequence": sequence, "created_at": 100 + sequence,
        "entry": {"type":"node_entered", "continuation_id":"00000000-0000-0000-0000-000000000003", "node_id":node}
    })).expect("journal fixture")
}

#[test]
fn workflow_projection_preserves_pending_branches_cycles_and_visits() {
    let run = workflow_run(true);
    let rows = RunProgress::workflow_rows(
        &run,
        &[entered("start", 1), entered("left", 2), entered("start", 3)],
        &[],
        &[],
    );
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].visits, 2);
    assert!(rows[0].links.contains("branch 1 → left"));
    assert!(rows[0].links.contains("branch 2 → right"));
    assert!(rows[1].links.contains("next → start"));
    assert_eq!(rows[2].status, "pending");
}

#[test]
fn missing_snapshot_shows_only_observed_path() {
    let run = workflow_run(false);
    let rows =
        RunProgress::workflow_rows(&run, &[entered("start", 1), entered("left", 2)], &[], &[]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].links, "observed → left");
}

#[test]
fn pipeline_projection_keeps_pending_members_and_retry_attempts() {
    let detail: PipelineRunDetail = serde_json::from_value(serde_json::json!({
        "run": {"id":"00000000-0000-0000-0000-000000000010", "pipeline_id":"00000000-0000-0000-0000-000000000011", "status":"running", "parameters":{}, "state":{}, "created_at":"2026-01-01T00:00:00Z",
            "pipeline_snapshot":{"name":"sample", "graph":{"members":[
                {"key":"a", "workflow_id":"00000000-0000-0000-0000-000000000002"},
                {"key":"b", "workflow_id":"00000000-0000-0000-0000-000000000002"}],
                "links":[{"id":"00000000-0000-0000-0000-000000000012", "from":"a", "to":"b", "on":"success"}]}}},
        "members": [], "attempts": [
            {"id":"00000000-0000-0000-0000-000000000013", "pipeline_run_id":"00000000-0000-0000-0000-000000000010", "member_key":"a", "workflow_id":"00000000-0000-0000-0000-000000000002", "attempt":1, "status":"failed", "created_at":"2026-01-01T00:00:01Z", "started_at":"2026-01-01T00:00:02Z", "finished_at":"2026-01-01T00:00:04Z"},
            {"id":"00000000-0000-0000-0000-000000000014", "pipeline_run_id":"00000000-0000-0000-0000-000000000010", "member_key":"a", "workflow_id":"00000000-0000-0000-0000-000000000002", "attempt":2, "status":"running", "created_at":"2026-01-01T00:00:05Z", "started_at":"2026-01-01T00:00:06Z"}
        ]
    })).expect("pipeline fixture");
    let rows = RunProgress::pipeline_rows(&detail);
    assert_eq!(rows[0].visits, 2);
    assert!(rows[0].links.contains("success → b"));
    assert_eq!(rows[1].status, "pending");
    assert_eq!(
        rows[2].finished_ms.unwrap() - rows[2].active_ms.unwrap(),
        2000
    );
    assert!(rows[3].name.contains("attempt #2"));
}

#[test]
fn gantt_uses_ticks_for_pure_nodes_and_freezes_stale_clock() {
    let rows = RunProgress::workflow_rows(&workflow_run(true), &[entered("start", 1)], &[], &[]);
    let progress = RunProgress {
        id: uuid::Uuid::nil(),
        kind: ProgressKind::Workflow,
        mode: ProgressMode::Gantt,
        rows,
        summary: vec![],
        json: vec![],
        effects: vec![],
        journal: vec![],
        inspection: None,
        inspection_scroll: 0,
        artifacts: vec![],
        artifact_selected: 0,
        download_path: None,
        pending_overwrite: None,
        selected: 0,
        stale: true,
        updated_at: Instant::now(),
        updated_ms: 200_000,
    };
    assert_eq!(progress.current_ms(), 200_000);
    assert!(progress.gantt_bar(&progress.rows[0], 20).contains('│'));
    assert!(
        progress
            .gantt_bar(&progress.rows[2], 20)
            .contains("pending")
    );
}

#[test]
fn workflow_retry_backoff_is_separate_from_current_effect() {
    let effect: WorkflowEffect = serde_json::from_value(serde_json::json!({
        "version":1, "id":"00000000-0000-0000-0000-000000000020",
        "workflow_run_id":"00000000-0000-0000-0000-000000000001",
        "continuation_id":"00000000-0000-0000-0000-000000000003",
        "sequence":1, "attempt":2, "node_id":"left",
        "request":{"type":"timer", "due_at":300}, "status":"running",
        "created_at":100, "updated_at":105
    }))
    .expect("effect fixture");
    let retry: WorkflowJournalRecord = serde_json::from_value(serde_json::json!({
        "version":1, "id":"00000000-0000-0000-0000-000000000021",
        "workflow_run_id":"00000000-0000-0000-0000-000000000001",
        "sequence":2, "created_at":102,
        "entry":{"type":"effect_retry_scheduled", "effect_id":effect.id, "attempt":2, "available_at":108}
    })).expect("retry fixture");
    let rows = RunProgress::workflow_rows(
        &workflow_run(true),
        &[entered("left", 1), retry],
        &[effect],
        &[],
    );
    assert!(rows.iter().any(|row| row.name.contains("effect #2")));
    let backoff = rows
        .iter()
        .find(|row| row.name.contains("backoff"))
        .expect("retry row");
    assert_eq!(
        backoff.finished_ms.unwrap() - backoff.created_ms.unwrap(),
        6000
    );
}

#[test]
fn proportional_gantt_splits_persisted_waiting_and_active_segments() {
    let row = ProgressRow {
        name: "member".into(),
        effect_id: None,
        member_run_id: None,
        status: "succeeded".into(),
        links: String::new(),
        visits: 1,
        attempt: Some(1),
        error: None,
        created_ms: Some(1000),
        active_ms: Some(3000),
        finished_ms: Some(9000),
        timed: true,
    };
    let progress = RunProgress {
        id: uuid::Uuid::nil(),
        kind: ProgressKind::Pipeline,
        mode: ProgressMode::Gantt,
        rows: vec![row],
        summary: vec![],
        json: vec![],
        effects: vec![],
        journal: vec![],
        inspection: None,
        inspection_scroll: 0,
        artifacts: vec![],
        artifact_selected: 0,
        download_path: None,
        pending_overwrite: None,
        selected: 0,
        stale: true,
        updated_at: Instant::now(),
        updated_ms: 9000,
    };
    let bar = progress.gantt_bar(&progress.rows[0], 40);
    assert!(bar.contains('░'));
    assert!(bar.contains('█'));
    assert!(bar.matches('█').count() > bar.matches('░').count());
}

#[tokio::test]
async fn artifact_download_requires_overwrite_confirmation() {
    let path = std::env::temp_dir().join(format!("runinator-artifact-{}", uuid::Uuid::new_v4()));
    std::fs::write(&path, b"original").unwrap();
    let server = "http://127.0.0.1:8080".to_string();
    let client = Client::with_credentials(StaticLocator::new(server), None).unwrap();
    let mut progress = RunProgress {
        id: uuid::Uuid::nil(),
        kind: ProgressKind::Workflow,
        mode: ProgressMode::Graph,
        rows: vec![],
        summary: vec![],
        json: vec![],
        effects: vec![],
        journal: vec![],
        inspection: Some(vec![]),
        inspection_scroll: 0,
        artifacts: vec![(uuid::Uuid::nil(), uuid::Uuid::nil())],
        artifact_selected: 0,
        download_path: None,
        pending_overwrite: None,
        selected: 0,
        stale: false,
        updated_at: Instant::now(),
        updated_ms: 0,
    };
    progress
        .save_artifact(&client, path.to_str().unwrap(), false)
        .await;
    assert_eq!(progress.pending_overwrite.as_deref(), path.to_str());
    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn failed_artifact_fetch_creates_no_destination() {
    let path = std::env::temp_dir().join(format!("runinator-artifact-{}", uuid::Uuid::new_v4()));
    let client = Client::with_credentials(StaticLocator::new("http://127.0.0.1:1"), None).unwrap();
    let mut progress = RunProgress {
        id: uuid::Uuid::nil(),
        kind: ProgressKind::Workflow,
        mode: ProgressMode::Graph,
        rows: vec![],
        summary: vec![],
        json: vec![],
        effects: vec![],
        journal: vec![],
        inspection: Some(vec![]),
        inspection_scroll: 0,
        artifacts: vec![(uuid::Uuid::nil(), uuid::Uuid::nil())],
        artifact_selected: 0,
        download_path: None,
        pending_overwrite: None,
        selected: 0,
        stale: false,
        updated_at: Instant::now(),
        updated_ms: 0,
    };
    progress
        .save_artifact(&client, path.to_str().unwrap(), false)
        .await;
    assert!(!path.exists());
    assert!(
        progress
            .inspection
            .as_ref()
            .unwrap()
            .iter()
            .any(|line| line.contains("Artifact download failed"))
    );
}
