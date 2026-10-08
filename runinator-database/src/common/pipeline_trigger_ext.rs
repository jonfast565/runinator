#[allow(unused_imports)]
use super::*;

pub(crate) trait PipelineTriggerExt {
    fn pipeline_trigger_parameters(&self) -> Value;
    fn pipeline_trigger_state(&self) -> Value;
    fn is_pipeline_trigger_excluded(&self, slot: DateTime<Utc>) -> Result<bool, SendableError>;
    fn next_allowed_pipeline_execution(
        &self,
        schedule: &ScheduleSpec,
        after: DateTime<Utc>,
    ) -> Result<DateTime<Utc>, SendableError>;
}

impl PipelineTriggerExt for PipelineTrigger {
    fn pipeline_trigger_parameters(&self) -> Value {
        self.configuration
            .get("parameters")
            .cloned()
            .unwrap_or_else(|| Value::Object(Default::default()))
    }

    fn pipeline_trigger_state(&self) -> Value {
        runinator_models::json!({
            "trigger": {
                "id": self.id,
                "kind": self.kind,
                "metadata": self.metadata
            }
        })
    }

    fn is_pipeline_trigger_excluded(&self, slot: DateTime<Utc>) -> Result<bool, SendableError> {
        trigger_exclusions(&self.configuration, self.blackout_start, self.blackout_end)?
            .contains(slot)
            .map_err(|error| -> SendableError { Box::new(error) })
    }

    fn next_allowed_pipeline_execution(
        &self,
        schedule: &ScheduleSpec,
        after: DateTime<Utc>,
    ) -> Result<DateTime<Utc>, SendableError> {
        trigger_exclusions(&self.configuration, self.blackout_start, self.blackout_end)?
            .next_after(schedule, after)
            .map_err(|error| -> SendableError { Box::new(error) })
    }
}
