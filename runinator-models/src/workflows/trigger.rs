use super::*;

mod workflow_trigger_kind;
pub use self::workflow_trigger_kind::WorkflowTriggerKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowTrigger {
    pub id: Option<Uuid>,
    pub workflow_id: Uuid,
    pub kind: WorkflowTriggerKind,
    pub enabled: bool,
    #[serde(default)]
    pub configuration: Value,
    pub next_execution: Option<DateTime<Utc>>,
    pub blackout_start: Option<DateTime<Utc>>,
    pub blackout_end: Option<DateTime<Utc>>,
    #[serde(default)]
    pub metadata: Value,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
}

impl runinator_platform::validation::Validate for WorkflowTrigger {
    fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        validate_trigger_window(self.blackout_start, self.blackout_end)?;
        runinator_platform::validation::dynamic_value("configuration", &self.configuration)?;
        runinator_platform::validation::dynamic_value("metadata", &self.metadata)?;
        Ok(())
    }
}

pub(crate) fn validate_trigger_window(
    start: Option<DateTime<Utc>>,
    end: Option<DateTime<Utc>>,
) -> Result<(), runinator_platform::validation::ValidationError> {
    match (start, end) {
        (Some(start), Some(end)) if start >= end => {
            Err(runinator_platform::validation::ValidationError::new(
                "blackout_end",
                "must be after blackout_start",
            ))
        }
        (Some(_), None) | (None, Some(_)) => {
            Err(runinator_platform::validation::ValidationError::new(
                "blackout_start",
                "blackout_start and blackout_end must be provided together",
            ))
        }
        _ => Ok(()),
    }
}
