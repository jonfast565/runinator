use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum DeliverySemantics {
    #[default]
    AtLeastOnce,
    Idempotent,
    Reconcilable,
}
