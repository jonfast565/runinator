use super::*;

#[derive(Debug, Subcommand)]
pub enum NotebookCellCommands {
    Show {
        id: Uuid,
    },
    Create {
        session: Uuid,
        file: PathBuf,
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        position: Option<i64>,
    },
    Update {
        id: Uuid,
        file: PathBuf,
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        position: Option<i64>,
    },
    Run {
        id: Uuid,
    },
    Cancel {
        id: Uuid,
    },
    Replay {
        id: Uuid,
    },
    Delete {
        id: Uuid,
    },
}
