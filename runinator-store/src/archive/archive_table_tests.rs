//! Persisted archive names, ordering, and primary-key contracts.

use super::*;

#[test]
fn archive_tables_preserve_persisted_names_and_inventory_order() {
    let names = [
        "workflow_ai_usage",
        "workflow_effect_output_events",
        "workflow_effect_dispatches",
        "workflow_effects",
        "workflow_journal_entries",
        "workflow_continuations",
        "workflow_vm_modules",
        "workflow_files",
        "pipeline_member_attempts",
        "workflow_runs",
        "workflow_trigger_firings",
        "pipeline_trigger_firings",
        "orchestration_pending_intents",
        "orchestration_commands",
        "orchestration_evidence",
        "external_operations",
        "workspace_leases",
        "orchestration_correlation_aliases",
        "orchestration_event_reductions",
        "orchestration_epochs",
        "ingress_events",
        "orchestration_bindings",
        "ingress_admissions",
        "pipeline_runs",
        "pipeline_revisions",
        "notification_deliveries",
        "notifications",
        "automation_records",
        "gates",
        "org_usage_ledger",
        "workflow_revisions",
        "agent_directives",
        "dead_letters",
        "audit_log",
        "idempotency_keys",
    ];
    assert_eq!(ArchiveTable::ALL.map(ArchiveTable::as_str), names);
    for (table, name) in ArchiveTable::ALL.into_iter().zip(names) {
        assert_eq!(ArchiveTable::from_str(name), Ok(table));
        assert_eq!(table.to_string(), name);
    }
}

#[test]
fn archive_table_parsing_rejects_noncanonical_names_with_the_original_error() {
    for name in [
        "",
        "unknown",
        "Workflow_Runs",
        " workflow_runs",
        "workflow_runs ",
        "workflow_runs\n",
        "'workflow_runs'",
    ] {
        assert_eq!(
            ArchiveTable::from_str(name),
            Err(format!("unsupported archive table '{name}'"))
        );
    }
}

#[test]
fn archive_tables_preserve_primary_key_columns() {
    for table in ArchiveTable::ALL {
        let expected = match table {
            ArchiveTable::WorkflowEffectOutputEvents | ArchiveTable::WorkflowAiUsage => "event_id",
            ArchiveTable::AgentDirectives => "directive_id",
            _ => "id",
        };
        assert_eq!(table.primary_key_column(), expected);
    }
}
