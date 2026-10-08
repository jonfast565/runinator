//! notifications, the policies that raise them, and per-channel delivery attempts.
//!
//! one of the role traits `DatabaseImpl` composes. bound on this directly when a caller only
//! needs this slice of the store.

use std::future::Future;

use super::QueueSnapshot;
use chrono::{DateTime, Utc};
use runinator_comm::{EffectCommand, NotificationEffectDispatchRecord};
use uuid::Uuid;

use runinator_models::notifications::ConversationReceipt;
use runinator_models::notifications::NewNotification;
use runinator_models::notifications::NewNotificationPolicy;
use runinator_models::notifications::Notification;
use runinator_models::notifications::NotificationChannel;
use runinator_models::notifications::NotificationDelivery;
use runinator_models::notifications::NotificationDeliveryStatus;
use runinator_models::notifications::NotificationEvent;
use runinator_models::notifications::NotificationInteraction;
use runinator_models::notifications::NotificationInteractionAction;
use runinator_models::notifications::NotificationInteractionTarget;
use runinator_models::notifications::NotificationPolicy;
use runinator_platform::errors::SendableError;

/// Core persistence operations for Runinator.
/// Notifications, the policies that raise them, and per-channel delivery attempts.
mod new_notification_delivery;
pub use new_notification_delivery::NewNotificationDelivery;

mod new_notification_interaction;
pub use new_notification_interaction::NewNotificationInteraction;

mod notification_store;
pub use notification_store::NotificationStore;
