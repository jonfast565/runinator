use super::*;

#[derive(Subcommand)]
pub(super) enum K8sCommand {
    /// Install isolated package execution namespaces, permissions, and network probes.
    ExecutorInstall(K8sExecutorArgs),
    /// Quiesce and erase only durable workspace state for the new format cutover.
    ResetWorkspaces(K8sWorkspaceResetArgs),
    /// Build (unless --skip-build) and apply the runinator stack to a cluster.
    Deploy(K8sDeployArgs),
    /// Apply only the Grafana dashboard, datasource, provider, deployment, and service resources.
    RedeployGrafana(K8sGrafanaArgs),
    /// Apply only the PostgreSQL Service and StatefulSet resources.
    RedeployDatabase(K8sDatabaseArgs),
    /// Rebuild the RabbitMQ default vhost after a confirmed message-store corruption.
    RecoverRabbitmq(K8sRabbitMqRecoveryArgs),
    /// Tear down the runinator stack from a cluster.
    Delete(K8sDeleteArgs),
}

impl K8sCommand {
    pub(super) fn kube_context(&self) -> Option<&str> {
        match self {
            Self::ExecutorInstall(args) => args.kube_context.as_deref(),
            Self::ResetWorkspaces(args) => args.kube_context.as_deref(),
            Self::Deploy(args) => args.kube_context.as_deref(),
            Self::RedeployGrafana(args) => args.kube_context.as_deref(),
            Self::RedeployDatabase(args) => args.kube_context.as_deref(),
            Self::RecoverRabbitmq(args) => args.kube_context.as_deref(),
            Self::Delete(args) => args.kube_context.as_deref(),
        }
    }

    pub(super) fn operation(&self) -> &'static str {
        match self {
            Self::ExecutorInstall(_) => "executor-install",
            Self::ResetWorkspaces(_) => "reset-workspaces",
            Self::Deploy(_) => "deploy",
            Self::RedeployGrafana(_) => "redeploy-grafana",
            Self::RedeployDatabase(_) => "redeploy-database",
            Self::RecoverRabbitmq(_) => "recover-rabbitmq",
            Self::Delete(_) => "delete",
        }
    }
}
