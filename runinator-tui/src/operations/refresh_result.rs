use super::*;
use futures_util::{FutureExt, future::LocalBoxFuture, stream::FuturesUnordered};

pub(super) enum RefreshResult {
    Workflows(Vec<WorkflowDefinition>),
    Runs(Vec<WorkflowRun>),
    Groups(Vec<ProvisionedGroup>),
    Replicas(ReplicaListResponse),
    Logs(Vec<RuntimeLogRecord>),
    Missions(Vec<OrchestrationBinding>),
    Approvals(Vec<Value>),
    Pipelines(Vec<Pipeline>),
    PipelineRuns(Vec<PipelineRun>),
    Profile(SystemProfileResponse),
    Failed(&'static str, String),
}

impl RefreshResult {
    pub(super) fn source(&self) -> &'static str {
        match self {
            Self::Workflows(_) => "Workflows",
            Self::Runs(_) => "Workflow Runs",
            Self::Groups(_) => "Components",
            Self::Replicas(_) => "Replicas",
            Self::Logs(_) => "Logs",
            Self::Missions(_) => "Missions",
            Self::Approvals(_) => "Attention",
            Self::Pipelines(_) => "Pipelines",
            Self::PipelineRuns(_) => "Pipeline Runs",
            Self::Profile(_) => "System",
            Self::Failed(source, _) => source,
        }
    }

    pub(super) fn apply(self, state: &mut State) {
        let source = self.source().to_string();
        if let Self::Failed(_, error) = self {
            if source == "Components" && !state.supports(RuntimeCapability::ReplicaScaling)
                || source == "Replicas" && !state.supports(RuntimeCapability::ReplicaObservation)
            {
                state.source_updated.insert(source, Instant::now());
                return;
            }
            state.source_errors.insert(source, error);
            return;
        }
        let selected = state.selected_id();
        state.source_errors.remove(&source);
        state.source_updated.insert(source, Instant::now());
        state.refreshed_at = Some(Instant::now());
        match self {
            Self::Workflows(value) => state.workflows = value,
            Self::Runs(value) => state.runs = value,
            Self::Groups(value) => state.groups = value,
            Self::Replicas(value) => state.replicas = Some(value),
            Self::Logs(value) if !state.logs_paused => state.logs = value,
            Self::Missions(value) => state.missions = value,
            Self::Approvals(value) => state.approvals = value,
            Self::Pipelines(value) => {
                state.mission_recipes = value
                    .iter()
                    .filter(|pipeline| {
                        pipeline.metadata.get("mission_authoring").is_some()
                            && pipeline
                                .metadata
                                .get("ingress")
                                .and_then(|v| v.get("scope"))
                                .and_then(Value::as_str)
                                .is_some_and(|v| v.starts_with("mission."))
                    })
                    .cloned()
                    .collect();
                state.pipelines = value;
            }
            Self::PipelineRuns(value) => state.pipeline_runs = value,
            Self::Profile(value) => {
                state.system_profile = Some(value);
                if !state.supports(RuntimeCapability::ReplicaScaling) {
                    state.source_errors.remove("Components");
                }
                if !state.supports(RuntimeCapability::ReplicaObservation) {
                    state.source_errors.remove("Replicas");
                }
            }
            _ => {}
        }
        state.restore_selection(selected);
    }
}

pub(super) fn requests(state: &State) -> FuturesUnordered<LocalBoxFuture<'static, RefreshResult>> {
    let mut requests: Vec<(&str, LocalBoxFuture<'static, RefreshResult>)> = Vec::new();
    macro_rules! request {
        ($name:literal, $client:ident, $expression:expr) => {{
            let $client = state.client.clone();
            requests.push((
                $name,
                async move {
                    match tokio::time::timeout(Duration::from_secs(4), $expression).await {
                        Ok(Ok(result)) => result,
                        Ok(Err(error)) => RefreshResult::Failed($name, error.to_string()),
                        Err(_) => RefreshResult::Failed(
                            $name,
                            "request timed out; showing last successful data".into(),
                        ),
                    }
                }
                .boxed_local(),
            ));
        }};
    }
    request!("Workflows", client, async {
        client.fetch_workflows().await.map(RefreshResult::Workflows)
    });
    request!("Workflow Runs", client, async {
        client
            .fetch_workflow_runs(None, None)
            .await
            .map(RefreshResult::Runs)
    });
    request!("Components", client, async {
        client.fetch_nodes().await.map(RefreshResult::Groups)
    });
    request!("Replicas", client, async {
        client
            .fetch_replicas(None, None)
            .await
            .map(RefreshResult::Replicas)
    });
    let query = RuntimeLogQuery {
        text: (!state.query.is_empty() && state.tab == Tab::Logs).then(|| state.query.clone()),
        level: state.log_level_filter.clone(),
        limit: Some(500),
        ..Default::default()
    };
    request!("Logs", client, async {
        client
            .fetch_runtime_logs(&query)
            .await
            .map(|v| RefreshResult::Logs(v.records))
    });
    request!("Missions", client, async {
        client
            .fetch_orchestrations_filtered(OrchestrationListQuery {
                scope_prefix: Some("mission."),
                limit: Some(200),
                ..Default::default()
            })
            .await
            .map(RefreshResult::Missions)
    });
    request!("Attention", client, async {
        client
            .fetch_approvals(None)
            .await
            .map(RefreshResult::Approvals)
    });
    request!("Pipelines", client, async {
        client.fetch_pipelines().await.map(RefreshResult::Pipelines)
    });
    request!("Pipeline Runs", client, async {
        client
            .fetch_pipeline_runs(None)
            .await
            .map(RefreshResult::PipelineRuns)
    });
    request!("System", client, async {
        client
            .fetch_system_profile()
            .await
            .map(RefreshResult::Profile)
    });
    requests.sort_by_key(|(name, _)| usize::from(*name != state.tab.name()));
    requests.into_iter().map(|(_, future)| future).collect()
}
