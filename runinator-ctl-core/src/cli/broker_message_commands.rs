use super::*;

#[derive(Debug, Subcommand)]
pub enum BrokerMessageCommands {
    /// List broker messages with optional correlation filters.
    List {
        #[arg(long)]
        workflow_run: Option<Uuid>,
        #[arg(long)]
        pipeline_run: Option<Uuid>,
        #[arg(long)]
        adapter: Option<Uuid>,
        #[arg(long)]
        channel: Option<String>,
        #[arg(long, default_value_t = 250)]
        limit: i64,
    },
}
