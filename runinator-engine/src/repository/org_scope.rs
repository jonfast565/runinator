use runinator_store::EngineStore;
use uuid::Uuid;

/// Resolve the owning org frozen into a workflow run. A live ownership transfer applies to future
/// admissions; it must not move an already-admitted run into another tenant's coordination space.
pub async fn org_id_for_workflow_run<T: EngineStore>(
    db: &T,
    workflow_run_id: Uuid,
) -> Option<Uuid> {
    let run = db
        .fetch_workflow_run(workflow_run_id)
        .await
        .ok()
        .flatten()?;
    run.workflow_snapshot.and_then(|snapshot| snapshot.org_id)
}

/// Resolve the owning org frozen into a pipeline run.
pub async fn org_id_for_pipeline_run<T: EngineStore>(
    db: &T,
    pipeline_run_id: Uuid,
) -> Option<Uuid> {
    let run = db
        .fetch_pipeline_run(pipeline_run_id)
        .await
        .ok()
        .flatten()?;
    run.pipeline_snapshot.and_then(|snapshot| snapshot.org_id)
}
