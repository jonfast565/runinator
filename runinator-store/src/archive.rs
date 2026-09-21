use std::{fmt, str::FromStr};

use chrono::{DateTime, Utc};
use runinator_models::value::Value;
use uuid::Uuid;

mod archive_table;
pub use self::archive_table::ArchiveTable;

mod table_data_policy;
pub use self::table_data_policy::TableDataPolicy;

macro_rules! table_policy {
    ($table:literal, $policy:ident) => {
        DatabaseTablePolicy {
            table: $table,
            policy: TableDataPolicy::$policy,
        }
    };
}

/// Exhaustive schema policy inventory. The database suite compares this list with the migrated
/// schema so adding a table without choosing its lifecycle is a test failure.
pub const DATABASE_TABLE_POLICIES: &[DatabaseTablePolicy] = &[
    table_policy!("adapter_deliveries", ServiceRetention),
    table_policy!("adapter_inspection", BoundedState),
    table_policy!("orchestration_debug_controls", BoundedState),
    table_policy!("agent_directives", ColdArchive),
    table_policy!("agent_enrollment_tokens", ServiceRetention),
    table_policy!("api_keys", ExplicitLifecycle),
    table_policy!("archive_marks", ServiceRetention),
    table_policy!("audit_log", ColdArchive),
    table_policy!("auth_sessions", ServiceRetention),
    table_policy!("automation_records", ColdArchive),
    table_policy!("broker_messages", ServiceRetention),
    table_policy!("broker_ingress_messages", ServiceRetention),
    table_policy!("broker_ingress_sessions", BoundedState),
    table_policy!("calendar_subscriptions", ExplicitLifecycle),
    table_policy!("catalog_items", ExplicitLifecycle),
    table_policy!("console_bindings", CascadeWithParent),
    table_policy!("console_cells", CascadeWithParent),
    table_policy!("console_functions", CascadeWithParent),
    table_policy!("console_sessions", ExplicitLifecycle),
    table_policy!("dead_letters", ColdArchive),
    table_policy!("execution_profile_agent_statuses", CascadeWithParent),
    table_policy!("execution_profile_operations", CascadeWithParent),
    table_policy!("execution_profile_revisions", CascadeWithParent),
    table_policy!("execution_profiles", ExplicitLifecycle),
    table_policy!("external_operations", ColdArchive),
    table_policy!("ingress_control_events", ServiceRetention),
    table_policy!("ingress_control_gates", BoundedState),
    table_policy!("freeze_windows", ExplicitLifecycle),
    table_policy!("function_adapter_workflows", CascadeWithParent),
    table_policy!("function_aliases", CascadeWithParent),
    table_policy!("function_artifacts", ServiceRetention),
    table_policy!("function_exports", CascadeWithParent),
    table_policy!("function_packages", ExplicitLifecycle),
    table_policy!("function_versions", ExplicitLifecycle),
    table_policy!("gates", ColdArchive),
    table_policy!("idempotency_keys", ColdArchive),
    table_policy!("ingress_admissions", ColdArchive),
    table_policy!("ingress_events", ColdArchive),
    table_policy!("notification_deliveries", ColdArchive),
    table_policy!("notification_interactions", CascadeWithParent),
    table_policy!("notification_conversations", CascadeWithParent),
    table_policy!("notification_policies", ExplicitLifecycle),
    table_policy!("notification_receipts", CascadeWithParent),
    table_policy!("notifications", ColdArchive),
    table_policy!("orchestration_adapter_polls", BoundedState),
    table_policy!("orchestration_adapter_poll_dispatches", ServiceRetention),
    table_policy!("orchestration_adapter_revisions", ExplicitLifecycle),
    table_policy!("orchestration_adapters", ExplicitLifecycle),
    table_policy!("orchestration_bindings", ColdArchive),
    table_policy!("orchestration_commands", ColdArchive),
    table_policy!("orchestration_correlation_aliases", ColdArchive),
    table_policy!("orchestration_epochs", ColdArchive),
    table_policy!("orchestration_event_reductions", ColdArchive),
    table_policy!("orchestration_evidence", ColdArchive),
    table_policy!("orchestration_pending_intents", ColdArchive),
    table_policy!("org_resource_groups", BoundedState),
    table_policy!("org_usage_ledger", ColdArchive),
    table_policy!("organizations", ExplicitLifecycle),
    table_policy!("pipeline_member_attempts", ColdArchive),
    table_policy!("pipeline_revisions", ColdArchive),
    table_policy!("pipeline_runs", ColdArchive),
    table_policy!("pipeline_trigger_firings", ColdArchive),
    table_policy!("pipeline_triggers", ExplicitLifecycle),
    table_policy!("pipelines", ExplicitLifecycle),
    table_policy!("replica_provider_registrations", CascadeWithParent),
    table_policy!("replica_samples", ServiceRetention),
    table_policy!("replicas", ServiceRetention),
    table_policy!("resource_grants", ExplicitLifecycle),
    table_policy!("resource_ownership", BoundedState),
    table_policy!("role_assignments", ExplicitLifecycle),
    table_policy!("service_accounts", ExplicitLifecycle),
    table_policy!("settings", BoundedState),
    table_policy!("teams", ExplicitLifecycle),
    table_policy!("user_identities", CascadeWithParent),
    table_policy!("users", ExplicitLifecycle),
    table_policy!("workflow_ai_usage", ColdArchive),
    table_policy!("workflow_continuations", ColdArchive),
    table_policy!("workflow_cooldowns", ServiceRetention),
    table_policy!("workflow_effect_dispatches", ColdArchive),
    table_policy!("workflow_effect_output_events", ColdArchive),
    table_policy!("workflow_effects", ColdArchive),
    table_policy!("workflow_files", ColdArchive),
    table_policy!("workflow_journal_entries", ColdArchive),
    table_policy!("workflow_mutexes", ServiceRetention),
    table_policy!("workflow_revisions", ColdArchive),
    table_policy!("workflow_run_event_sources", CascadeWithParent),
    table_policy!("workflow_run_pending_interrupts", CascadeWithParent),
    table_policy!("workflow_runs", ColdArchive),
    table_policy!("workflow_timer_interrupts", CascadeWithParent),
    table_policy!("workflow_trigger_firings", ColdArchive),
    table_policy!("workflow_triggers", ExplicitLifecycle),
    table_policy!("workflow_vm_modules", ColdArchive),
    table_policy!("workflows", ExplicitLifecycle),
    table_policy!("workspace_leases", ColdArchive),
    table_policy!("durable_workspaces", ExplicitLifecycle),
    table_policy!("workspace_snapshots", ExplicitLifecycle),
    table_policy!("workspace_checkouts", ServiceRetention),
    table_policy!("workspace_objects", ExplicitLifecycle),
    table_policy!("workspace_receipts", ServiceRetention),
    table_policy!("workspace_downloads", ServiceRetention),
    table_policy!("workspace_gc_state", ServiceRetention),
    table_policy!("workspace_gc_objects", ServiceRetention),
    table_policy!("workspace_retired_packs", ServiceRetention),
    table_policy!("workspace_readers", ServiceRetention),
    table_policy!("workspace_transfers", ServiceRetention),
    table_policy!("workspace_pins", ServiceRetention),
];

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::ArchiveTable;

    #[test]
    fn archive_tables_round_trip_through_the_persisted_table_name() {
        for table in ArchiveTable::ALL {
            assert_eq!(ArchiveTable::from_str(table.as_str()), Ok(table));
        }
    }

    #[test]
    fn only_effect_output_events_use_an_event_id_primary_key() {
        assert_eq!(
            ArchiveTable::WorkflowEffectOutputEvents.primary_key_column(),
            "event_id"
        );
        assert_eq!(
            ArchiveTable::WorkflowJournalEntries.primary_key_column(),
            "id"
        );
    }
}

mod database_table_policy;
pub use database_table_policy::DatabaseTablePolicy;

mod archive_mark;
pub use archive_mark::ArchiveMark;

mod archive_row;
pub use archive_row::ArchiveRow;
