use super::*;

#[derive(Debug, Subcommand)]
pub enum CatalogCommands {
    NodeKinds,
    TriggerKinds,
    Enums,
}
