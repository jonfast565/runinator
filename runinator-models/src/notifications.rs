use crate::auth::ResourceType;
use crate::value::Value;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::optional_text;
use runinator_platform::validation::required_text;

fn default_severity() -> String {
    "info".to_string()
}

mod notification_event;
pub use self::notification_event::NotificationEvent;

mod notification_severity;
pub use self::notification_severity::NotificationSeverity;

mod notification_channel;
pub use self::notification_channel::NotificationChannel;

fn default_true() -> bool {
    true
}

mod notification_delivery_status;
pub use self::notification_delivery_status::NotificationDeliveryStatus;

mod notification_interaction_state;
pub use self::notification_interaction_state::NotificationInteractionState;

mod notification_interaction_input;
pub use self::notification_interaction_input::NotificationInteractionInput;

fn default_interaction_input() -> NotificationInteractionInput {
    NotificationInteractionInput::None
}

mod notification_interaction_target;
pub use self::notification_interaction_target::NotificationInteractionTarget;

mod notification;
pub use notification::Notification;

mod new_notification;
pub use new_notification::NewNotification;

mod notification_policy;
pub use notification_policy::NotificationPolicy;

mod new_notification_policy;
pub use new_notification_policy::NewNotificationPolicy;

mod notification_delivery;
pub use notification_delivery::NotificationDelivery;

mod notification_interaction_action;
pub use notification_interaction_action::NotificationInteractionAction;

mod notification_interaction;
pub use notification_interaction::NotificationInteraction;

mod conversation_receipt;
pub use conversation_receipt::ConversationReceipt;

mod external_interaction_response;
pub use external_interaction_response::ExternalInteractionResponse;

mod notification_interaction_action_request;
pub use notification_interaction_action_request::NotificationInteractionActionRequest;
