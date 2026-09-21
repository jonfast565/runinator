use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NotificationDeliveryStatus {
    /// persisted, not yet handed to the action outbox.
    #[default]
    Pending,
    /// dispatched to a worker through the action channel; awaiting its result.
    Dispatched,
    Delivered,
    Failed,
}

impl NotificationDeliveryStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            NotificationDeliveryStatus::Pending => "pending",
            NotificationDeliveryStatus::Dispatched => "dispatched",
            NotificationDeliveryStatus::Delivered => "delivered",
            NotificationDeliveryStatus::Failed => "failed",
        }
    }
}

impl TryFrom<&str> for NotificationDeliveryStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "pending" => Ok(NotificationDeliveryStatus::Pending),
            "dispatched" => Ok(NotificationDeliveryStatus::Dispatched),
            "delivered" => Ok(NotificationDeliveryStatus::Delivered),
            "failed" => Ok(NotificationDeliveryStatus::Failed),
            other => Err(format!("unknown notification delivery status '{other}'")),
        }
    }
}
