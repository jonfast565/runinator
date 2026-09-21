use super::*;

/// An append-only execution-history event. This replaces node-run history without making the UI
/// infer transitions from mutable continuation rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkflowJournalEntry {
    Entered {
        continuation_id: Uuid,
        instruction_pointer: usize,
    },
    Transitioned {
        continuation_id: Uuid,
        instruction_pointer: usize,
    },
    /// An author-facing graph node began executing. Unlike an effect receipt, this also covers
    /// pure nodes such as Config, Transform, and Assert.
    NodeEntered {
        continuation_id: Uuid,
        node_id: String,
    },
    Forked {
        continuation_id: Uuid,
        children: Vec<Uuid>,
        join_key: String,
    },
    EffectRequested {
        effect_id: Uuid,
        /// The yielding opcode. Together with the run's frozen module this identifies the graph
        /// node that requested the effect, even after its continuation moves on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instruction_pointer: Option<usize>,
    },
    EffectSettled {
        effect_id: Uuid,
        status: WorkflowEffectStatus,
    },
    /// A failed effect was re-armed by its node's retry policy rather than settled. The attempt is
    /// the one about to run, so a reader can tell attempt 2 of 3 from the terminal that follows it.
    EffectRetryScheduled {
        effect_id: Uuid,
        attempt: u32,
        available_at: i64,
    },
    Completed {
        continuation_id: Uuid,
        value: Value,
    },
    Failed {
        continuation_id: Uuid,
        message: String,
        /// The last graph node entered by this continuation, if failure happened during inline
        /// evaluation before an effect could be requested.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<String>,
    },
    /// A thread was frozen and a handler continuation started beside it.
    Interrupted {
        continuation_id: Uuid,
        handler_continuation_id: Uuid,
        source: InterruptSource,
    },
    /// A handler finished and handed control back.
    InterruptResolved {
        continuation_id: Uuid,
        handler_continuation_id: Uuid,
        outcome: WorkflowInterruptOutcome,
    },
}

impl WorkflowJournalEntry {
    pub fn timeline_category(&self) -> WorkflowTimelineCategory {
        match self {
            Self::NodeEntered { .. } | Self::EffectRetryScheduled { .. } | Self::Failed { .. } => {
                WorkflowTimelineCategory::User
            }
            Self::Entered { .. }
            | Self::Transitioned { .. }
            | Self::Forked { .. }
            | Self::EffectRequested { .. }
            | Self::EffectSettled { .. }
            | Self::Completed { .. }
            | Self::Interrupted { .. }
            | Self::InterruptResolved { .. } => WorkflowTimelineCategory::System,
        }
    }
}
