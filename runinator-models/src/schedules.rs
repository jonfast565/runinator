//! scheduling policy: how many runs of a workflow may overlap, what happens to cron slots missed
//! while the engine was down, and the freeze windows that suspend firing entirely.

use crate::rbac::ScopeRef;
use crate::value::Value;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::optional_text;
use runinator_platform::validation::positive_limit;
use runinator_platform::validation::required_text;

fn default_schedule_timezone() -> String {
    "UTC".to_string()
}

mod schedule_recurrence;
pub use self::schedule_recurrence::ScheduleRecurrence;

mod schedule_weekday;
pub use self::schedule_weekday::ScheduleWeekday;

mod concurrency_policy;
pub use self::concurrency_policy::ConcurrencyPolicy;

mod catchup_policy;
pub use self::catchup_policy::CatchupPolicy;

/// default lateness a `skip` catch-up tolerates before treating a slot as missed. every firing is
/// slightly late (the loop polls), so without a grace `skip` would drop every run.
pub const DEFAULT_CATCHUP_GRACE_SECONDS: i64 = 60;

/// how many slots one `fire_all` catch-up replays per trigger per tick. bounded so a trigger that
/// was down for a week cannot flood the run table and the wake queue in a single pass.
pub const DEFAULT_CATCHUP_MAX_SLOTS: i64 = 25;

fn default_enabled() -> bool {
    true
}

mod firing_outcome;
pub use self::firing_outcome::FiringOutcome;

mod trigger_firing_record;
pub use trigger_firing_record::TriggerFiringRecord;

mod trigger_firing_page;
pub use trigger_firing_page::TriggerFiringPage;

// hand-written so an empty batch does not require the run type to be `Default`.

/// per-request cap on backfilled slots. a year of a minutely cron is half a million runs, so the
/// endpoint refuses to be the thing that fills the run table by accident.
pub const DEFAULT_BACKFILL_LIMIT: i64 = 100;

/// the maximum a caller may raise [`BackfillRequest::limit`] to.
pub const MAX_BACKFILL_LIMIT: i64 = 1000;

#[cfg(test)]
#[path = "schedules_tests.rs"]
mod tests;

mod schedule_spec;
pub use schedule_spec::ScheduleSpec;

mod calendar_subscription;
pub use calendar_subscription::CalendarSubscription;

mod new_calendar_subscription_record;
pub use new_calendar_subscription_record::NewCalendarSubscriptionRecord;

mod calendar_subscription_secret;
pub use calendar_subscription_secret::CalendarSubscriptionSecret;

mod workflow_concurrency;
pub use workflow_concurrency::WorkflowConcurrency;

mod trigger_catchup;
pub use trigger_catchup::TriggerCatchup;

mod freeze_window;
pub use freeze_window::FreezeWindow;

mod scheduled_trigger;
pub use scheduled_trigger::ScheduledTrigger;

mod schedule_entry;
pub use schedule_entry::ScheduleEntry;

mod new_freeze_window;
pub use new_freeze_window::NewFreezeWindow;

mod trigger_firing_batch;
pub use trigger_firing_batch::TriggerFiringBatch;

mod backfill_request;
pub use backfill_request::BackfillRequest;

mod backfill_response;
pub use backfill_response::BackfillResponse;
