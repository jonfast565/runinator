use super::*;

#[derive(Debug, Subcommand)]
pub enum IngressCommands {
    /// Inspect and control direct external ingress.
    External {
        #[command(subcommand)]
        command: ExternalIngressCommands,
    },
    /// Inspect and control broker ingress.
    Broker {
        #[command(subcommand)]
        command: BrokerIngressCommands,
    },
    /// Inspect broker message traces.
    Messages {
        #[command(subcommand)]
        command: BrokerMessageCommands,
    },
    /// Inspect broker dead letters.
    DeadLetters {
        #[command(subcommand)]
        command: DeadLetterCommands,
    },
}
