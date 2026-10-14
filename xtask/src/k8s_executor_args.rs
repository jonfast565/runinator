use clap::Args;

#[derive(Args, Debug)]
pub(super) struct K8sExecutorArgs {
    #[arg(long)]
    pub kube_context: Option<String>,
    #[arg(long, default_value = "runinator-executions")]
    pub namespace: String,
    #[arg(long, default_value = "runinator-builds")]
    pub build_namespace: String,
    #[arg(long, default_value = "runinator")]
    pub worker_namespace: String,
    #[arg(long)]
    pub runner_image: String,
    /// render the namespaced resources without contacting a cluster.
    #[arg(long)]
    pub render_only: bool,
}
