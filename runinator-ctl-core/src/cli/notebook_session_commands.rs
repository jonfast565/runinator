use super::*;

#[derive(Debug, Subcommand)]
pub enum NotebookSessionCommands {
    List,
    Show { id: Uuid },
    Create { name: String },
    Rename { id: Uuid, name: String },
    Clear { id: Uuid },
    Delete { id: Uuid },
}
