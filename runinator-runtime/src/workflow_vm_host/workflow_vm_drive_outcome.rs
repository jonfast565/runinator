use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowVmDriveOutcome {
    Yielded {
        workflow_run_id: Uuid,
    },
    Forked {
        workflow_run_id: Uuid,
    },
    Joined {
        workflow_run_id: Uuid,
    },
    Completed {
        workflow_run_id: Uuid,
        settled_run_id: Option<Uuid>,
    },
    Failed {
        workflow_run_id: Uuid,
        settled_run_id: Option<Uuid>,
    },
    Interrupted {
        workflow_run_id: Uuid,
    },
    InterruptResolved {
        workflow_run_id: Uuid,
        settled_run_id: Option<Uuid>,
    },
}

impl WorkflowVmDriveOutcome {
    pub fn workflow_run_id(&self) -> Uuid {
        match self {
            Self::Yielded { workflow_run_id }
            | Self::Forked { workflow_run_id }
            | Self::Joined { workflow_run_id }
            | Self::Completed {
                workflow_run_id, ..
            }
            | Self::Failed {
                workflow_run_id, ..
            }
            | Self::Interrupted { workflow_run_id }
            | Self::InterruptResolved {
                workflow_run_id, ..
            } => *workflow_run_id,
        }
    }
}
