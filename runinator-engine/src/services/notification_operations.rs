//! application service for notifications and notification policies.

use std::sync::Arc;

use runinator_broker_core::{AppEvent, AppEventKind, UiEventPublisher, emit};
use runinator_models::notifications::NewNotification;
use runinator_models::notifications::NewNotificationPolicy;
use runinator_models::notifications::Notification;
use runinator_models::notifications::NotificationDelivery;
use runinator_models::notifications::NotificationPolicy;
use runinator_platform::errors::SendableError;
use runinator_store::{EngineStore, roles::NotificationStore};
use uuid::Uuid;

use crate::repository;

/// Coordinates notification writes with their UI invalidations.
#[derive(Clone)]
pub struct NotificationOperations<T> {
    store: Arc<T>,
    events: UiEventPublisher,
}

impl<T> NotificationOperations<T> {
    pub fn new(store: Arc<T>, events: UiEventPublisher) -> Self {
        Self { store, events }
    }

    fn changed(&self) {
        emit(
            &self.events,
            AppEvent::global(AppEventKind::NotificationsChanged),
        );
    }
}

impl<T: EngineStore + NotificationStore> NotificationOperations<T> {
    async fn hydrate(&self, mut notification: Notification) -> Result<Notification, SendableError> {
        notification.interaction = self
            .store
            .fetch_notification_interaction(notification.id)
            .await?;
        Ok(notification)
    }

    pub async fn list(
        &self,
        org_id: Option<Uuid>,
        user_id: Uuid,
        unread_only: bool,
        limit: i64,
    ) -> Result<Vec<Notification>, SendableError> {
        let notifications = repository::fetch_notifications(
            self.store.as_ref(),
            org_id,
            user_id,
            unread_only,
            limit,
        )
        .await?;
        let mut hydrated = Vec::with_capacity(notifications.len());
        for notification in notifications {
            hydrated.push(self.hydrate(notification).await?);
        }
        Ok(hydrated)
    }

    pub async fn create(
        &self,
        notification: &NewNotification,
    ) -> Result<Notification, SendableError> {
        let created = repository::create_notification(self.store.as_ref(), notification).await?;
        emit(
            &self.events,
            AppEvent::new(
                created.org_id,
                AppEventKind::NotificationCreated {
                    notification_id: created.notification.id,
                },
            ),
        );
        self.hydrate(created.notification).await
    }

    pub async fn fetch(
        &self,
        org_id: Option<Uuid>,
        notification_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Notification>, SendableError> {
        match repository::fetch_notification(self.store.as_ref(), org_id, notification_id, user_id)
            .await?
        {
            Some(notification) => self.hydrate(notification).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn mark_read(
        &self,
        org_id: Option<Uuid>,
        notification_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Notification>, SendableError> {
        let notification = repository::mark_notification_read(
            self.store.as_ref(),
            org_id,
            notification_id,
            user_id,
        )
        .await?;
        if notification.is_some() {
            self.changed();
        }
        match notification {
            Some(notification) => self.hydrate(notification).await.map(Some),
            None => Ok(None),
        }
    }

    pub async fn delete(
        &self,
        org_id: Option<Uuid>,
        notification_id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, SendableError> {
        let deleted =
            repository::delete_notification(self.store.as_ref(), org_id, notification_id, user_id)
                .await?;
        if deleted {
            self.changed();
        }
        Ok(deleted)
    }

    pub async fn mark_all_read(
        &self,
        org_id: Option<Uuid>,
        user_id: Uuid,
    ) -> Result<u64, SendableError> {
        let count =
            repository::mark_all_notifications_read(self.store.as_ref(), org_id, user_id).await?;
        self.changed();
        Ok(count)
    }

    pub async fn list_policies(
        &self,
        org_id: Option<Uuid>,
        workflow_id: Option<Uuid>,
    ) -> Result<Vec<NotificationPolicy>, SendableError> {
        repository::fetch_notification_policies(self.store.as_ref(), org_id, workflow_id).await
    }

    pub async fn fetch_policy(
        &self,
        policy_id: Uuid,
    ) -> Result<Option<NotificationPolicy>, SendableError> {
        repository::fetch_notification_policy(self.store.as_ref(), policy_id).await
    }

    pub async fn create_policy(
        &self,
        policy: &NewNotificationPolicy,
    ) -> Result<NotificationPolicy, SendableError> {
        repository::create_notification_policy(self.store.as_ref(), policy).await
    }

    pub async fn update_policy(
        &self,
        policy_id: Uuid,
        policy: &NewNotificationPolicy,
    ) -> Result<Option<NotificationPolicy>, SendableError> {
        repository::update_notification_policy(self.store.as_ref(), policy_id, policy).await
    }

    pub async fn delete_policy(&self, policy_id: Uuid) -> Result<bool, SendableError> {
        repository::delete_notification_policy(self.store.as_ref(), policy_id).await
    }

    pub async fn deliveries(
        &self,
        notification_id: Uuid,
    ) -> Result<Vec<NotificationDelivery>, SendableError> {
        repository::fetch_notification_deliveries(self.store.as_ref(), notification_id).await
    }
}
