use super::*;

/// One durable scheduler decision. A skipped decision may summarize consecutive slots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerFiringRecord {
    pub id: Uuid,
    pub trigger_id: Uuid,
    pub first_slot: String,
    pub last_slot: String,
    pub slot_count: i64,
    pub run_id: Option<Uuid>,
    pub scheduler_id: String,
    pub outcome: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}
