use super::*;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ArchiveTable {
    WorkflowRuns,
    WorkflowVmModules,
    WorkflowContinuations,
    WorkflowEffects,
    WorkflowEffectOutputEvents,
    WorkflowAiUsage,
    WorkflowEffectDispatches,
    WorkflowJournalEntries,
    WorkflowTriggerFirings,
    PipelineRuns,
    PipelineMemberAttempts,
    PipelineTriggerFirings,
    PipelineRevisions,
    Notifications,
    NotificationDeliveries,
    AutomationRecords,
    Gates,
    OrgUsageLedger,
    WorkflowRevisions,
    WorkflowFiles,
    IngressAdmissions,
    IngressEvents,
    OrchestrationBindings,
    OrchestrationEpochs,
    OrchestrationEventReductions,
    OrchestrationPendingIntents,
    OrchestrationCommands,
    OrchestrationEvidence,
    ExternalOperations,
    WorkspaceLeases,
    OrchestrationCorrelationAliases,
    AgentDirectives,
    DeadLetters,
    AuditLog,
    IdempotencyKeys,
}

impl ArchiveTable {
    pub const ALL: [ArchiveTable; 35] = [
        ArchiveTable::WorkflowAiUsage,
        ArchiveTable::WorkflowEffectOutputEvents,
        ArchiveTable::WorkflowEffectDispatches,
        ArchiveTable::WorkflowEffects,
        ArchiveTable::WorkflowJournalEntries,
        ArchiveTable::WorkflowContinuations,
        ArchiveTable::WorkflowVmModules,
        ArchiveTable::WorkflowFiles,
        ArchiveTable::PipelineMemberAttempts,
        ArchiveTable::WorkflowRuns,
        ArchiveTable::WorkflowTriggerFirings,
        ArchiveTable::PipelineTriggerFirings,
        ArchiveTable::OrchestrationPendingIntents,
        ArchiveTable::OrchestrationCommands,
        ArchiveTable::OrchestrationEvidence,
        ArchiveTable::ExternalOperations,
        ArchiveTable::WorkspaceLeases,
        ArchiveTable::OrchestrationCorrelationAliases,
        ArchiveTable::OrchestrationEventReductions,
        ArchiveTable::OrchestrationEpochs,
        ArchiveTable::IngressEvents,
        ArchiveTable::OrchestrationBindings,
        ArchiveTable::IngressAdmissions,
        ArchiveTable::PipelineRuns,
        ArchiveTable::PipelineRevisions,
        ArchiveTable::NotificationDeliveries,
        ArchiveTable::Notifications,
        ArchiveTable::AutomationRecords,
        ArchiveTable::Gates,
        ArchiveTable::OrgUsageLedger,
        ArchiveTable::WorkflowRevisions,
        ArchiveTable::AgentDirectives,
        ArchiveTable::DeadLetters,
        ArchiveTable::AuditLog,
        ArchiveTable::IdempotencyKeys,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ArchiveTable::WorkflowRuns => "workflow_runs",
            ArchiveTable::WorkflowVmModules => "workflow_vm_modules",
            ArchiveTable::WorkflowContinuations => "workflow_continuations",
            ArchiveTable::WorkflowEffects => "workflow_effects",
            ArchiveTable::WorkflowEffectOutputEvents => "workflow_effect_output_events",
            ArchiveTable::WorkflowAiUsage => "workflow_ai_usage",
            ArchiveTable::WorkflowEffectDispatches => "workflow_effect_dispatches",
            ArchiveTable::WorkflowJournalEntries => "workflow_journal_entries",
            ArchiveTable::WorkflowTriggerFirings => "workflow_trigger_firings",
            ArchiveTable::PipelineRuns => "pipeline_runs",
            ArchiveTable::PipelineMemberAttempts => "pipeline_member_attempts",
            ArchiveTable::PipelineTriggerFirings => "pipeline_trigger_firings",
            ArchiveTable::PipelineRevisions => "pipeline_revisions",
            ArchiveTable::Notifications => "notifications",
            ArchiveTable::NotificationDeliveries => "notification_deliveries",
            ArchiveTable::AutomationRecords => "automation_records",
            ArchiveTable::Gates => "gates",
            ArchiveTable::OrgUsageLedger => "org_usage_ledger",
            ArchiveTable::WorkflowRevisions => "workflow_revisions",
            ArchiveTable::WorkflowFiles => "workflow_files",
            ArchiveTable::IngressAdmissions => "ingress_admissions",
            ArchiveTable::IngressEvents => "ingress_events",
            ArchiveTable::OrchestrationBindings => "orchestration_bindings",
            ArchiveTable::OrchestrationEpochs => "orchestration_epochs",
            ArchiveTable::OrchestrationEventReductions => "orchestration_event_reductions",
            ArchiveTable::OrchestrationPendingIntents => "orchestration_pending_intents",
            ArchiveTable::OrchestrationCommands => "orchestration_commands",
            ArchiveTable::OrchestrationEvidence => "orchestration_evidence",
            ArchiveTable::ExternalOperations => "external_operations",
            ArchiveTable::WorkspaceLeases => "workspace_leases",
            ArchiveTable::OrchestrationCorrelationAliases => "orchestration_correlation_aliases",
            ArchiveTable::AgentDirectives => "agent_directives",
            ArchiveTable::DeadLetters => "dead_letters",
            ArchiveTable::AuditLog => "audit_log",
            ArchiveTable::IdempotencyKeys => "idempotency_keys",
        }
    }

    pub fn primary_key_column(self) -> &'static str {
        match self {
            ArchiveTable::WorkflowEffectOutputEvents | ArchiveTable::WorkflowAiUsage => "event_id",
            ArchiveTable::AgentDirectives => "directive_id",
            _ => "id",
        }
    }
}

impl fmt::Display for ArchiveTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ArchiveTable {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "workflow_vm_modules" => Ok(ArchiveTable::WorkflowVmModules),
            "workflow_continuations" => Ok(ArchiveTable::WorkflowContinuations),
            "workflow_effects" => Ok(ArchiveTable::WorkflowEffects),
            "workflow_effect_output_events" => Ok(ArchiveTable::WorkflowEffectOutputEvents),
            "workflow_ai_usage" => Ok(ArchiveTable::WorkflowAiUsage),
            "workflow_effect_dispatches" => Ok(ArchiveTable::WorkflowEffectDispatches),
            "workflow_journal_entries" => Ok(ArchiveTable::WorkflowJournalEntries),
            "workflow_runs" => Ok(ArchiveTable::WorkflowRuns),
            "workflow_trigger_firings" => Ok(ArchiveTable::WorkflowTriggerFirings),
            "pipeline_runs" => Ok(ArchiveTable::PipelineRuns),
            "pipeline_member_attempts" => Ok(ArchiveTable::PipelineMemberAttempts),
            "pipeline_trigger_firings" => Ok(ArchiveTable::PipelineTriggerFirings),
            "pipeline_revisions" => Ok(ArchiveTable::PipelineRevisions),
            "notifications" => Ok(ArchiveTable::Notifications),
            "notification_deliveries" => Ok(ArchiveTable::NotificationDeliveries),
            "automation_records" => Ok(ArchiveTable::AutomationRecords),
            "gates" => Ok(ArchiveTable::Gates),
            "org_usage_ledger" => Ok(ArchiveTable::OrgUsageLedger),
            "workflow_revisions" => Ok(ArchiveTable::WorkflowRevisions),
            "workflow_files" => Ok(ArchiveTable::WorkflowFiles),
            "ingress_admissions" => Ok(ArchiveTable::IngressAdmissions),
            "ingress_events" => Ok(ArchiveTable::IngressEvents),
            "orchestration_bindings" => Ok(ArchiveTable::OrchestrationBindings),
            "orchestration_epochs" => Ok(ArchiveTable::OrchestrationEpochs),
            "orchestration_event_reductions" => Ok(ArchiveTable::OrchestrationEventReductions),
            "orchestration_pending_intents" => Ok(ArchiveTable::OrchestrationPendingIntents),
            "orchestration_commands" => Ok(ArchiveTable::OrchestrationCommands),
            "orchestration_evidence" => Ok(ArchiveTable::OrchestrationEvidence),
            "external_operations" => Ok(ArchiveTable::ExternalOperations),
            "workspace_leases" => Ok(ArchiveTable::WorkspaceLeases),
            "orchestration_correlation_aliases" => {
                Ok(ArchiveTable::OrchestrationCorrelationAliases)
            }
            "agent_directives" => Ok(ArchiveTable::AgentDirectives),
            "dead_letters" => Ok(ArchiveTable::DeadLetters),
            "audit_log" => Ok(ArchiveTable::AuditLog),
            "idempotency_keys" => Ok(ArchiveTable::IdempotencyKeys),
            other => Err(format!("unsupported archive table '{other}'")),
        }
    }
}
