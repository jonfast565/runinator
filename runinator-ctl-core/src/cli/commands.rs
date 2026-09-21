use super::*;

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Store a local authenticated session for auth-enabled servers. Credentials come from the
    /// global `--username`/`--password` options, and are prompted for when absent.
    Login,
    /// Revoke the stored session for the selected server and remove it locally.
    Logout,
    /// Manage the authenticated user's profile, sessions, and personal API keys.
    Account {
        #[command(subcommand)]
        command: AccountCommands,
    },
    /// Manage platform identities, teams, service keys, and policy.
    Admin {
        #[command(subcommand)]
        command: AdminCommands,
    },
    /// Manage generic resource grants and ownership.
    Access {
        #[command(subcommand)]
        command: AccessCommands,
    },
    /// Inspect and edit platform billing rates.
    Billing {
        #[command(subcommand)]
        command: BillingCommands,
    },
    /// Inspect authoring metadata catalogs.
    Catalog {
        #[command(subcommand)]
        command: CatalogCommands,
    },
    /// Show API, supervisor, and active-run health.
    Status,
    /// Diagnose harness wiring across adapters, workers, profiles, settings, and ingress scopes.
    Doctor,
    /// Inspect and run workflow definitions.
    Workflows {
        #[command(subcommand)]
        command: WorkflowCommands,
    },
    /// Inspect and control workflow runs.
    Runs {
        #[command(subcommand)]
        command: RunCommands,
    },
    /// Inspect and resolve approval requests.
    Approvals {
        #[command(subcommand)]
        command: ApprovalCommands,
    },
    /// Read and manage the notification inbox and delivery policies.
    Notifications {
        #[command(subcommand)]
        command: NotificationCommands,
    },
    /// Inspect and decide workflow gates.
    Gates {
        #[command(subcommand)]
        command: GateCommands,
    },
    /// Inspect workflow triggers.
    Triggers {
        #[command(subcommand)]
        command: TriggerCommands,
    },
    /// Manage freeze windows that suspend trigger firing.
    Freeze {
        #[command(subcommand)]
        command: FreezeCommands,
    },
    /// Manage reusable workflow input files.
    Files {
        #[command(subcommand)]
        command: FileCommands,
    },
    /// Manage durable console sessions and cells without opening the interactive console.
    Notebooks {
        #[command(subcommand)]
        command: NotebookCommands,
    },
    /// Publish and promote packaged functions.
    Functions {
        #[command(subcommand)]
        command: FunctionCommands,
    },
    /// Browse durable revisions and transfer native or OCI workspace archives.
    Workspaces {
        #[command(subcommand)]
        command: WorkspaceCommands,
    },
    /// Inspect and run pipelines. Pipeline *shape* is pack-managed (an `.rrx` pipeline block, applied by
    /// `workflows apply`); these verbs read and drive what a pack defined.
    Pipelines {
        #[command(subcommand)]
        command: PipelineCommands,
    },
    /// Inspect and control durable correlated orchestration instances.
    Orchestrations {
        #[command(subcommand)]
        command: OrchestrationCommands,
    },
    /// Inspect and control external and broker ingress.
    Ingress {
        #[command(subcommand)]
        command: IngressCommands,
    },
    /// Inspect the authorization audit trail.
    Audit {
        #[command(subcommand)]
        command: AuditCommands,
    },
    /// Browse durable external-item and automation-event records.
    Records {
        #[command(subcommand)]
        command: RecordCommands,
    },
    /// Start, inspect, and steer AI mission orchestrations. These commands are also exposed by
    /// `runinatorctl mcp`, giving Claude Code and Codex a narrow, auditable mission surface.
    Missions {
        #[command(subcommand)]
        command: MissionCommands,
    },
    /// Serve MCP on stdin/stdout. Expose every runinatorctl command as a tool.
    /// An MCP client should launch this command; it speaks JSON-RPC, so
    /// command output is captured into tool results instead of being printed.
    Mcp {
        /// Also expose every enabled workflow as a tool that starts a run of it. Off by default:
        /// the tool list is context the model pays for on every turn, and a fleet of workflows
        /// would bury the commands that author them.
        #[arg(long)]
        workflow_tools: bool,
        /// Expose only read/evidence/intent controls. Use this profile in a Claude Code mission
        /// phase to prevent the harness from reaching the general control plane or starting work.
        #[arg(long, conflicts_with = "workflow_tools")]
        mission_only: bool,
        /// Fence every reduced mission tool call to this binding UUID.
        #[arg(long, requires = "mission_only")]
        mission_id: Option<Uuid>,
        /// Seconds one command may run before its tool call gives up.
        #[arg(long, default_value_t = 300)]
        timeout: u64,
    },
    /// Open a durable, multiline REXRAP execution console.
    Console {
        /// Resume a session by UUID or name.
        #[arg(long)]
        session: Option<String>,
        /// Create and use a new named session.
        #[arg(long = "new")]
        new_session: Option<String>,
        /// Execute one cell and exit.
        #[arg(short = 'e', long)]
        execute: Option<String>,
        /// Execute a REXRAP cell read from a file and exit.
        #[arg(short, long)]
        file: Option<PathBuf>,
        /// Return as soon as an effectful cell has started.
        #[arg(long)]
        no_follow: bool,
        /// Use the plain line editor instead of the terminal UI.
        #[arg(long)]
        plain: bool,
    },
    /// Open the full-screen operations console.
    Tui,
    /// Inspect provider/action metadata.
    Providers {
        #[command(subcommand)]
        command: ProviderCommands,
    },
    /// List artifacts produced by workflow effects.
    Artifacts {
        #[command(subcommand)]
        command: ArtifactCommands,
    },
    /// Compile, decompile, format, and check the rexrap workflow language.
    #[command(name = "rexrap")]
    RexRap {
        #[command(subcommand)]
        command: RexRapCommands,
    },
    /// Manage the unified settings store: secrets and config.
    Settings {
        #[command(subcommand)]
        command: SettingsCommands,
    },
    /// Configure and operate execution profiles.
    ExecutionProfiles {
        #[command(subcommand)]
        command: ExecutionProfileCommands,
    },
    /// Plan and apply the one-time migration to UUID-backed namespace aliases.
    Namespaces {
        #[command(subcommand)]
        command: NamespaceCommands,
    },
    /// Spin up, scale, and stop worker/waker nodes on demand.
    Nodes {
        #[command(subcommand)]
        command: NodeCommands,
    },
    /// Manage organizations, their resource allocation, and usage/cost.
    Orgs {
        #[command(subcommand)]
        command: OrgCommands,
    },
    /// Inspect the registered runtime replicas behind the fleet.
    Replicas {
        #[command(subcommand)]
        command: ReplicaCommands,
    },
    /// Enroll and manage externally hosted worker agents.
    Agents {
        #[command(subcommand)]
        command: AgentCommands,
    },
}
