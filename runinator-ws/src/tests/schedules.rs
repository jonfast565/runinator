use axum::{
    Extension,
    body::Body,
    http::{Request, StatusCode, header},
};
use runinator_broker_core::UiEventPublisher;
use runinator_engine::services::SchedulingOperations;
use tower::ServiceExt;

use super::*;

#[tokio::test]
async fn calendar_routes_receive_the_database_extension() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let service = Arc::new(SchedulingOperations::new(
        db.clone(),
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
        None,
    ));
    let app = crate::handlers::schedules::routes(db)
        .layer(Extension(service))
        .layer(Extension(user_ctx(Uuid::now_v7())));

    let download = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/schedules/calendar.ics?scope=user")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(download.status(), StatusCode::OK);
    assert_eq!(
        download.headers().get(header::CONTENT_TYPE),
        Some(&header::HeaderValue::from_static(
            "text/calendar; charset=utf-8"
        ))
    );

    let subscription = app
        .oneshot(
            Request::builder()
                .uri("/calendar/unknown/runinator.ics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(subscription.status(), StatusCode::NOT_FOUND);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn calendar_without_an_org_exports_the_platform_scope() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let service = Arc::new(SchedulingOperations::new(
        db.clone(),
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
        None,
    ));
    let app = crate::handlers::schedules::routes(db)
        .layer(Extension(service))
        .layer(Extension(AuthContext::local_owner()));

    let response = app
        .oneshot(
            Request::builder()
                .uri("/schedules/calendar.ics?scope=organization")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&body).contains("X-WR-CALNAME:Runinator platform schedules"));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn schedule_list_marks_source_declared_and_manual_cron_triggers() {
    let (db, path) = test_db().await;
    let mut declared = workflow(Some(Uuid::now_v7()), "nightly-report");
    declared.definition = WorkflowGraph::from_value(json!({
        "start": "start",
        "nodes": [
            { "id": "start", "kind": "start", "transitions": { "next": { "$node": "done" } } },
            { "id": "done", "kind": "end" }
        ],
        "metadata": {
            "triggers": [
                { "kind": "cron", "cron": "" },
                { "kind": "cron", "cron": "0 2 * * *" }
            ]
        }
    }))
    .unwrap();
    let workflow_id = declared.id.unwrap();
    crate::repository::import_workflow_bundle(
        &db,
        WorkflowBundle {
            workflows: vec![declared],
            triggers: vec![],
        },
    )
    .await
    .unwrap();
    let mut manual = trigger(None, workflow_id);
    manual.kind = WorkflowTriggerKind::Cron;
    manual.configuration = json!({ "cron": "*/15 * * * *" });
    manual.enabled = false;
    crate::repository::upsert_workflow_trigger(&db, &manual)
        .await
        .unwrap();

    let db = Arc::new(db);
    let service = Arc::new(SchedulingOperations::new(
        db.clone(),
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
        None,
    ));
    let app = crate::handlers::schedules::routes(db)
        .layer(Extension(service))
        .layer(Extension(AuthContext::local_owner()));
    let response = app
        .oneshot(
            Request::builder()
                .uri("/schedules?scope=platform")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let entries: Vec<runinator_models::schedules::ScheduleEntry> =
        serde_json::from_slice(&body).unwrap();
    // the empty declaration materializes nothing; both real cron triggers list, disabled included.
    assert_eq!(entries.len(), 2);
    let declared = entries
        .iter()
        .find(|entry| entry.declared_in_source)
        .expect("declared cron trigger is listed");
    assert_eq!(declared.owner_name, "nightly-report");
    assert_eq!(declared.declaration_index, Some(1));
    assert!(declared.owner.enabled());
    let manual = entries
        .iter()
        .find(|entry| !entry.declared_in_source)
        .expect("manual cron trigger is listed");
    assert_eq!(manual.declaration_index, None);
    assert!(!manual.owner.enabled());
    assert!(matches!(
        manual.schedule.recurrence,
        runinator_models::schedules::ScheduleRecurrence::Cron { ref expression }
            if expression == "*/15 * * * *"
    ));

    let _ = std::fs::remove_file(path);
}
