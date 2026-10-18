#[allow(unused_imports)]
use super::*;

/// one cron trigger of a workflow or pipeline, flattened for listing every schedule in one place.
/// `schedule` is the normalized recurrence (a legacy bare `cron` becomes a UTC cron spec).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleEntry {
    pub owner: ScheduledTrigger,
    pub owner_name: String,
    #[serde(default)]
    pub namespace: Option<String>,
    #[serde(default)]
    pub org_id: Option<Uuid>,
    pub schedule: ScheduleSpec,
    #[serde(default)]
    pub exclusions: Vec<ScheduleSpec>,
    /// true when the trigger is materialized from the owner's source, so an edit must change that
    /// source; a direct row edit would be replaced on the next save or pack apply.
    pub declared_in_source: bool,
    /// position of the declaring entry in a workflow's `definition.metadata.triggers`, when it
    /// could be resolved unambiguously.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declaration_index: Option<usize>,
}
