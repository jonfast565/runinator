use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::replicas::{TriggerActorType, TriggerSourceKind};
use crate::schedules::WorkflowConcurrency;
use crate::value::Value;
use crate::workflows::{WorkflowRun, WorkflowStatus, WorkflowTriggerKind};

mod pipeline_failure_policy;
pub use self::pipeline_failure_policy::PipelineFailurePolicy;

mod pipeline_member_failure_mode;
pub use self::pipeline_member_failure_mode::PipelineMemberFailureMode;

fn default_true() -> bool {
    true
}

mod pipeline_link_selector;
pub use self::pipeline_link_selector::PipelineLinkSelector;

mod pipeline_join_mode;
pub use self::pipeline_join_mode::PipelineJoinMode;

/// a bare name is a member with no failure-mode override (takes the pipeline default at import).

// pipelinedefaults derives clone but not partialeq; pipelinespec's partialeq needs it.

pub const PIPELINE_GRAPH_VERSION: u32 = 1;

mod pipeline_member_attempt_status;
pub use self::pipeline_member_attempt_status::PipelineMemberAttemptStatus;

mod pipeline_defaults;
pub use pipeline_defaults::PipelineDefaults;

mod pipeline_link_spec;
pub use pipeline_link_spec::PipelineLinkSpec;

mod pipeline_join_spec;
pub use pipeline_join_spec::PipelineJoinSpec;

mod pipeline_spec;
pub use pipeline_spec::PipelineSpec;

mod pipeline_member_spec;
pub use pipeline_member_spec::PipelineMemberSpec;

mod pipeline_trigger_spec;
pub use pipeline_trigger_spec::PipelineTriggerSpec;

mod pipeline_bundle;
pub use pipeline_bundle::PipelineBundle;

mod pipeline_member;
pub use pipeline_member::PipelineMember;

mod pipeline_link;
pub use pipeline_link::PipelineLink;

mod pipeline_join;
pub use pipeline_join::PipelineJoin;

mod pipeline_graph;
pub use pipeline_graph::PipelineGraph;

mod pipeline;
pub use pipeline::Pipeline;

mod pipeline_member_attempt;
pub use pipeline_member_attempt::PipelineMemberAttempt;

mod pipeline_run_edge_state;
pub use pipeline_run_edge_state::PipelineRunEdgeState;

mod pipeline_run_join_state;
pub use pipeline_run_join_state::PipelineRunJoinState;

mod pipeline_trigger;
pub use pipeline_trigger::PipelineTrigger;

mod pipeline_run;
pub use pipeline_run::PipelineRun;

mod pipeline_execution_context;
pub use pipeline_execution_context::PipelineExecutionContext;

mod pipeline_run_detail;
pub use pipeline_run_detail::PipelineRunDetail;
