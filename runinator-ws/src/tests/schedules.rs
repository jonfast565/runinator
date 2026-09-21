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
