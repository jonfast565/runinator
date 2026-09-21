use std::path::PathBuf;
use uuid::Uuid;

use chrono::{DateTime, Utc};
use clap::{Parser, Subcommand, ValueEnum};
use runinator_models::provisioning::ProvisionBackend;
use runinator_models::replicas::{ReplicaKind, ReplicaStatus};
use runinator_models::semver::SemVerBump;
use runinator_models::settings::SettingKind;
use runinator_rexrap::TypePolicy;

mod cli_bump_level;
pub use self::cli_bump_level::CliBumpLevel;

mod cli_setting_kind;
pub use self::cli_setting_kind::CliSettingKind;

mod cli_typing;
pub use self::cli_typing::CliTyping;

mod cli_timeline_format;
pub use self::cli_timeline_format::CliTimelineFormat;

mod cli_calendar_scope;
pub use self::cli_calendar_scope::CliCalendarScope;

mod cli_provision_backend;
pub use self::cli_provision_backend::CliProvisionBackend;

mod cli_node_kind;
pub use self::cli_node_kind::CliNodeKind;

#[derive(Debug, Parser)]
#[command(
    name = "runinatorctl",
    about = "Control Runinator from the command line"
)]
pub struct Cli {
    #[arg(
        long,
        global = true,
        env = "RUNINATOR_API_BASE_URL",
        default_value = "http://127.0.0.1:8080/"
    )]
    pub api_base_url: String,

    /// API key or access token presented as `Authorization: Bearer …` (needed when the web
    /// service has auth enabled).
    #[arg(long, global = true, env = "RUNINATOR_API_KEY")]
    pub api_key: Option<String>,

    /// Username to sign in with when the server enforces auth and no session is stored yet.
    #[arg(long, global = true, env = "RUNINATOR_USERNAME")]
    pub username: Option<String>,

    /// Password for `--username`. Prefer the environment variable so it stays out of shell
    /// history and process listings.
    #[arg(
        long,
        global = true,
        env = "RUNINATOR_PASSWORD",
        hide_env_values = true
    )]
    pub password: Option<String>,

    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Commands,
}

mod commands;
pub use self::commands::Commands;

mod account_commands;
pub use self::account_commands::AccountCommands;

mod account_session_commands;
pub use self::account_session_commands::AccountSessionCommands;

mod personal_key_commands;
pub use self::personal_key_commands::PersonalKeyCommands;

mod admin_commands;
pub use self::admin_commands::AdminCommands;

mod admin_user_commands;
pub use self::admin_user_commands::AdminUserCommands;

mod admin_team_commands;
pub use self::admin_team_commands::AdminTeamCommands;

mod admin_api_key_commands;
pub use self::admin_api_key_commands::AdminApiKeyCommands;

mod policy_commands;
pub use self::policy_commands::PolicyCommands;

mod runtime_policy_commands;
pub use self::runtime_policy_commands::RuntimePolicyCommands;

mod access_commands;
pub use self::access_commands::AccessCommands;

mod access_grant_commands;
pub use self::access_grant_commands::AccessGrantCommands;

mod access_owner_commands;
pub use self::access_owner_commands::AccessOwnerCommands;

mod billing_commands;
pub use self::billing_commands::BillingCommands;

mod catalog_commands;
pub use self::catalog_commands::CatalogCommands;

mod namespace_commands;
pub use self::namespace_commands::NamespaceCommands;

mod cli_replica_kind;
pub use self::cli_replica_kind::CliReplicaKind;

mod cli_replica_status;
pub use self::cli_replica_status::CliReplicaStatus;

mod replica_commands;
pub use self::replica_commands::ReplicaCommands;

mod agent_commands;
pub use self::agent_commands::AgentCommands;

mod org_commands;
pub use self::org_commands::OrgCommands;

mod org_member_commands;
pub use self::org_member_commands::OrgMemberCommands;

mod node_commands;
pub use self::node_commands::NodeCommands;

mod settings_commands;
pub use self::settings_commands::SettingsCommands;

mod execution_profile_commands;
pub use self::execution_profile_commands::ExecutionProfileCommands;

mod rex_rap_commands;
pub use self::rex_rap_commands::RexRapCommands;

mod workflow_commands;
pub use self::workflow_commands::WorkflowCommands;

mod run_commands;
pub use self::run_commands::RunCommands;

mod artifact_commands;
pub use self::artifact_commands::ArtifactCommands;

mod breakpoint_commands;
pub use self::breakpoint_commands::BreakpointCommands;

mod terminal_commands;
pub use self::terminal_commands::TerminalCommands;

mod approval_commands;
pub use self::approval_commands::ApprovalCommands;

mod trigger_commands;
pub use self::trigger_commands::TriggerCommands;

mod freeze_commands;
pub use self::freeze_commands::FreezeCommands;

mod calendar_commands;
pub use self::calendar_commands::CalendarCommands;

mod file_commands;
pub use self::file_commands::FileCommands;

mod notebook_commands;
pub use self::notebook_commands::NotebookCommands;

mod notebook_session_commands;
pub use self::notebook_session_commands::NotebookSessionCommands;

mod notebook_cell_commands;
pub use self::notebook_cell_commands::NotebookCellCommands;

mod pipeline_commands;
pub use self::pipeline_commands::PipelineCommands;

mod pipeline_owner_commands;
pub use self::pipeline_owner_commands::PipelineOwnerCommands;

mod pipeline_trigger_commands;
pub use self::pipeline_trigger_commands::PipelineTriggerCommands;

mod orchestration_commands;
pub use self::orchestration_commands::OrchestrationCommands;

mod mission_commands;
pub use self::mission_commands::MissionCommands;

mod orchestration_adapter_commands;
pub use self::orchestration_adapter_commands::OrchestrationAdapterCommands;

mod cli_inspection_mode;
pub use self::cli_inspection_mode::CliInspectionMode;

mod cli_delivery_decision;
pub use self::cli_delivery_decision::CliDeliveryDecision;

mod orchestration_operation_commands;
pub use self::orchestration_operation_commands::OrchestrationOperationCommands;

mod cli_operation_resolution;
pub use self::cli_operation_resolution::CliOperationResolution;

mod orchestration_debug_commands;
pub use self::orchestration_debug_commands::OrchestrationDebugCommands;

mod cli_inquiry_decision;
pub use self::cli_inquiry_decision::CliInquiryDecision;

mod function_commands;
pub use self::function_commands::FunctionCommands;

mod provider_commands;
pub use self::provider_commands::ProviderCommands;

mod notification_commands;
pub use self::notification_commands::NotificationCommands;

mod notification_policy_commands;
pub use self::notification_policy_commands::NotificationPolicyCommands;

mod gate_commands;
pub use self::gate_commands::GateCommands;

mod ingress_commands;
pub use self::ingress_commands::IngressCommands;

mod external_ingress_commands;
pub use self::external_ingress_commands::ExternalIngressCommands;

mod broker_ingress_commands;
pub use self::broker_ingress_commands::BrokerIngressCommands;

mod broker_message_commands;
pub use self::broker_message_commands::BrokerMessageCommands;

mod dead_letter_commands;
pub use self::dead_letter_commands::DeadLetterCommands;

mod audit_commands;
pub use self::audit_commands::AuditCommands;

mod record_commands;
pub use self::record_commands::RecordCommands;

mod workspace_commands;
pub use self::workspace_commands::WorkspaceCommands;

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
