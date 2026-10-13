use super::*;
use axum::extract::Query;
use runinator_broker_core::UiEventPublisher;
use runinator_engine::services::NotificationOperations;
use runinator_models::notifications::NewNotification;
use runinator_ws_runtime::handlers::notifications::{self, NotificationsListQuery};

#[tokio::test]
async fn personal_owner_notification_receipts_are_separate_from_authenticated_users() {
    let (db, path) = test_db().await;
    let db = Arc::new(db);
    let service = Arc::new(NotificationOperations::new(
        db.clone(),
        UiEventPublisher::new(Arc::new(InMemoryBroker::new())),
    ));
    let notification = service
        .create(&NewNotification {
            channel: "in_app".into(),
            severity: "info".into(),
            title: "Local notification".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let (status, _) = notifications::list_notifications::<SqliteDb>(
        Extension(db.clone()),
        Extension(service.clone()),
        Extension(AuthContext::local_owner()),
        Query(NotificationsListQuery {
            unread: None,
            limit: None,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = notifications::mark_notification_read::<SqliteDb>(
        Extension(db.clone()),
        Extension(service.clone()),
        Extension(AuthContext::local_owner()),
        Path(notification.id),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        service
            .fetch(None, notification.id, Uuid::nil())
            .await
            .unwrap()
            .unwrap()
            .read_at
            .is_some()
    );
    assert!(
        service
            .fetch(None, notification.id, Uuid::new_v4())
            .await
            .unwrap()
            .unwrap()
            .read_at
            .is_none()
    );
    let (status, _) = notifications::delete_notification::<SqliteDb>(
        Extension(db.clone()),
        Extension(service.clone()),
        Extension(AuthContext::local_owner()),
        Path(notification.id),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        service
            .list(None, Uuid::nil(), false, 100)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        service
            .list(None, Uuid::new_v4(), false, 100)
            .await
            .unwrap()
            .len(),
        1
    );
    let _ = std::fs::remove_file(path);
}
