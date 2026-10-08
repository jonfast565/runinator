use super::*;
use runinator_models::artifacts::{ArtifactKind, ArtifactPath, ArtifactRef};
use runinator_models::orchestration::{IngressPolicy, OrchestrationPolicy};
use runinator_models::pipelines::{
    PIPELINE_GRAPH_VERSION, PipelineBundle, PipelineExecutionContext, PipelineGraph, PipelineJoin,
    PipelineLink, PipelineMember, PipelineRun, PipelineRunDetail, PipelineRunEdgeState,
    PipelineRunJoinState, PipelineSpec, PipelineTrigger,
};
use runinator_models::replicas::{TriggerActorType, TriggerSourceKind, WorkflowRunProvenance};
use runinator_models::revisions::{PipelineRevision, RevisionAuthor, RevisionSource};
use runinator_models::runs::RunSearch;
use runinator_models::settings::{SettingBinding, SettingKind};
use uuid::Uuid;

pub async fn upsert_pipeline<T: DefinitionStore>(
    db: &T,
    pipeline: &Pipeline,
) -> Result<Pipeline, SendableError> {
    upsert_pipeline_with_author(db, pipeline, &RevisionAuthor::system(RevisionSource::Api)).await
}

pub(crate) async fn bind_pipeline_ingress_settings<T: EngineStore>(
    db: &T,
    pipeline: &mut Pipeline,
    prior: Option<&Pipeline>,
) -> Result<(), SendableError> {
    let Some(raw_policy) = pipeline.metadata.get("ingress") else {
        return Ok(());
    };
    let mut policy: IngressPolicy = serde_json::from_value(raw_policy.clone().into())
        .map_err(|error| invalid_pipeline(format!("invalid pipeline ingress policy: {error}")))?;
    let prior_policy = prior
        .and_then(|pipeline| pipeline.metadata.get("ingress"))
        .map(|value| serde_json::from_value::<IngressPolicy>(value.clone().into()))
        .transpose()
        .map_err(|error| {
            invalid_pipeline(format!("invalid prior pipeline ingress policy: {error}"))
        })?;
    bind_ingress_policy_settings(db, pipeline.org_id, &mut policy, prior_policy.as_ref()).await?;
    let metadata = pipeline
        .metadata
        .as_object_mut()
        .ok_or_else(|| invalid_pipeline("pipeline metadata must be an object"))?;
    metadata.insert(
        "ingress".into(),
        serde_json::to_value(policy)
            .map_err(|error| invalid_pipeline(format!("invalid pipeline ingress policy: {error}")))?
            .into(),
    );
    Ok(())
}

async fn bind_ingress_policy_settings<T: EngineStore>(
    db: &T,
    org_id: Option<Uuid>,
    policy: &mut IngressPolicy,
    prior: Option<&IngressPolicy>,
) -> Result<(), SendableError> {
    let mut bindings = Vec::new();
    for predicate in policy
        .routes
        .iter()
        .flat_map(|route| route.predicates.iter())
    {
        let Some((scope, name)) = predicate.config_reference() else {
            continue;
        };
        let authored_path = ArtifactPath::new(Some(scope.to_string()), name);
        let prior = prior.and_then(|policy| {
            policy.setting_bindings.iter().find(|binding| {
                binding.kind == SettingKind::Config
                    && binding.reference.authored_path.as_ref() == Some(&authored_path)
            })
        });
        let record = match prior.filter(|binding| !binding.reference.id.is_nil()) {
            Some(binding) => db
                .fetch_setting_by_id(org_id, binding.reference.id)
                .await?
                .filter(|record| record.org_id == org_id && record.kind == SettingKind::Config),
            None => {
                db.fetch_setting(
                    org_id,
                    SettingKind::Config,
                    scope.to_string(),
                    name.to_string(),
                )
                .await?
            }
        }
        .ok_or_else(|| {
            crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
                "ingress config setting '{}' was not found",
                authored_path.qualified()
            ))
        })?;
        if bindings
            .iter()
            .any(|binding: &SettingBinding| binding.reference.id == record.id)
        {
            continue;
        }
        bindings.push(SettingBinding {
            kind: SettingKind::Config,
            reference: ArtifactRef::current(ArtifactKind::Setting, record.id, Some(authored_path)),
        });
    }
    policy.setting_bindings = bindings;
    Ok(())
}

/// Read every config-bound predicate against its current UUID-targeted value without rewriting the
/// policy's source reference. The temporary values are skipped by serde, preserving live lookup in
/// active admission snapshots.
pub(crate) async fn resolve_ingress_policy_settings<T: EngineStore>(
    db: &T,
    org_id: Option<Uuid>,
    policy: &IngressPolicy,
) -> Result<IngressPolicy, SendableError> {
    resolve_ingress_policy_settings_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        org_id,
        policy,
    )
    .await
}

pub(crate) async fn resolve_ingress_policy_settings_with_cipher<T: EngineStore>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    org_id: Option<Uuid>,
    policy: &IngressPolicy,
) -> Result<IngressPolicy, SendableError> {
    let mut values = std::collections::HashMap::new();
    for binding in &policy.setting_bindings {
        let path = binding.reference.authored_path.as_ref().ok_or_else(|| {
            crate::errors::INGRESS_CONFIG_BINDING_INVALID
                .error("ingress config binding is missing its authored path")
        })?;
        values.insert(
            path.clone(),
            crate::settings::config_value_for_binding_with_cipher(cipher, db, org_id, binding)
                .await?,
        );
    }
    let mut resolved = policy.clone();
    for predicate in resolved
        .routes
        .iter_mut()
        .flat_map(|route| route.predicates.iter_mut())
    {
        let Some((scope, name)) = predicate.config_reference() else {
            continue;
        };
        let path = ArtifactPath::new(Some(scope.to_string()), name);
        let value = values.get(&path).cloned().ok_or_else(|| {
            crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
                "ingress config setting '{}' is not bound",
                path.qualified()
            ))
        })?;
        match predicate.operator {
            runinator_models::orchestration::IngressPredicateOperator::In if !value.is_array() => {
                return Err(crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
                    "ingress config setting '{}' must be an array for an 'in' predicate",
                    path.qualified()
                )));
            }
            runinator_models::orchestration::IngressPredicateOperator::Contains
                if !value.is_string() || value.as_str().is_some_and(str::is_empty) =>
            {
                return Err(crate::errors::INGRESS_CONFIG_BINDING_INVALID.error(format!(
                    "ingress config setting '{}' must be a non-empty string for a 'contains' predicate",
                    path.qualified()
                )));
            }
            _ => {}
        }
        predicate.resolved_value = Some(value);
    }
    Ok(resolved)
}

pub async fn upsert_pipeline_with_author<T: DefinitionStore>(
    db: &T,
    pipeline: &Pipeline,
    author: &RevisionAuthor,
) -> Result<Pipeline, SendableError> {
    validate_pipeline(pipeline)?;
    let duplicate_key = db.fetch_pipelines().await?.into_iter().any(|candidate| {
        candidate.id != pipeline.id
            && candidate.org_id == pipeline.org_id
            && candidate.artifact_key() == pipeline.artifact_key()
    });
    if duplicate_key {
        return Err(invalid_pipeline(format!(
            "pipeline stable key '{}' is already in use in this scope",
            pipeline.artifact_key()
        )));
    }
    validate_member_workflow_paths(db, pipeline).await?;
    let saved = db.upsert_pipeline(pipeline).await?;
    if let Some(revision) = PipelineRevision::from_pipeline(&saved, author) {
        db.insert_pipeline_revision(&revision).await?;
    }
    Ok(saved)
}

fn invalid_pipeline(message: impl Into<String>) -> SendableError {
    Box::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        message.into(),
    ))
}

fn validate_mapping(value: &Value) -> Result<(), SendableError> {
    runinator_workflows::validate_expression(value)
        .map_err(|error| invalid_pipeline(error.to_string()))?;
    fn walk(value: &Value) -> Result<(), SendableError> {
        match value {
            Value::Array(values) => values.iter().try_for_each(walk),
            Value::Object(object) => {
                if let Some(reference) = object.get("$ref").and_then(Value::as_object)
                    && let Some(root) = reference.get("node").and_then(Value::as_str)
                    && !matches!(root, "source" | "members")
                {
                    return Err(invalid_pipeline(format!(
                        "unsupported pipeline mapping root '{root}'"
                    )));
                }
                if let Some(call) = object.get("$call").and_then(Value::as_str) {
                    let leaf = call.rsplit('.').next().unwrap_or(call);
                    if !runinator_workflows::PureIntrinsics::contains(leaf)
                        && !runinator_workflows::is_higher_order(leaf)
                    {
                        return Err(invalid_pipeline(format!(
                            "pipeline mapping call '{call}' is not pure"
                        )));
                    }
                }
                object.values().try_for_each(walk)
            }
            _ => Ok(()),
        }
    }
    walk(value)
}

fn validate_pipeline(pipeline: &Pipeline) -> Result<(), SendableError> {
    validate_pipeline_identity(pipeline)?;
    if !pipeline.graph.is_current() {
        return Err(invalid_pipeline(
            "pipeline graph requires source pack reimport",
        ));
    }
    if pipeline.concurrency.max_concurrent_runs < 0 {
        return Err(invalid_pipeline("max_concurrent_runs cannot be negative"));
    }
    let mut members = std::collections::HashSet::new();
    for member in &pipeline.graph.members {
        canonical_path(&member.key, "pipeline member")?;
        if !members.insert(member.key.as_str()) {
            return Err(invalid_pipeline(format!(
                "duplicate or non-canonical pipeline member key '{}'; expected namespace.key",
                member.key
            )));
        }
    }
    let mut links = std::collections::HashSet::new();
    let mut link_ids = std::collections::HashSet::new();
    let mut inbound: std::collections::HashMap<&str, Vec<&PipelineLink>> =
        std::collections::HashMap::new();
    let mut adjacency: std::collections::HashMap<&str, Vec<&str>> =
        std::collections::HashMap::new();
    for link in &pipeline.graph.links {
        if !members.contains(link.from.as_str()) || !members.contains(link.to.as_str()) {
            return Err(invalid_pipeline(format!(
                "pipeline link {} -> {} names an unknown member",
                link.from, link.to
            )));
        }
        if link.from == link.to
            || !links.insert((link.from.as_str(), link.to.as_str()))
            || !link_ids.insert(link.id)
        {
            return Err(invalid_pipeline(format!(
                "duplicate, self, or reused-id pipeline link {} -> {}",
                link.from, link.to
            )));
        }
        validate_mapping(&link.parameters)?;
        if link.enabled {
            inbound.entry(&link.to).or_default().push(link);
            adjacency.entry(&link.from).or_default().push(&link.to);
        }
    }
    fn cyclic<'a>(
        node: &'a str,
        adjacency: &std::collections::HashMap<&'a str, Vec<&'a str>>,
        visiting: &mut std::collections::HashSet<&'a str>,
        done: &mut std::collections::HashSet<&'a str>,
    ) -> bool {
        if done.contains(node) {
            return false;
        }
        if !visiting.insert(node) {
            return true;
        }
        if adjacency.get(node).is_some_and(|next| {
            next.iter()
                .any(|next| cyclic(next, adjacency, visiting, done))
        }) {
            return true;
        }
        visiting.remove(node);
        done.insert(node);
        false
    }
    let mut visiting = std::collections::HashSet::new();
    let mut done = std::collections::HashSet::new();
    if members
        .iter()
        .any(|member| cyclic(member, &adjacency, &mut visiting, &mut done))
    {
        return Err(invalid_pipeline("pipeline graph contains a cycle"));
    }
    for (target, incoming) in &inbound {
        if incoming.len() > 1 && !pipeline.graph.joins.contains_key(*target) {
            return Err(invalid_pipeline(format!(
                "member '{target}' has multiple inbound links but no join"
            )));
        }
    }
    for (key, join) in &pipeline.graph.joins {
        if key != &join.target || !members.contains(key.as_str()) {
            return Err(invalid_pipeline(format!(
                "join '{key}' has an invalid target"
            )));
        }
        let incoming = inbound
            .get(key.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();
        if incoming.len() < 2 {
            return Err(invalid_pipeline(format!(
                "join '{key}' requires at least two enabled inputs"
            )));
        }
        if join.mode == runinator_models::pipelines::PipelineJoinMode::FirstSuccess
            && incoming
                .iter()
                .any(|link| link.on != runinator_models::pipelines::PipelineLinkSelector::Success)
        {
            return Err(invalid_pipeline(format!(
                "first_success join '{key}' requires success selectors"
            )));
        }
        validate_mapping(&join.parameters)?;
    }

    let ingress = pipeline
        .metadata
        .get("ingress")
        .map(|value| {
            serde_json::from_value::<IngressPolicy>(value.clone().into()).map_err(|error| {
                invalid_pipeline(format!("invalid pipeline ingress policy: {error}"))
            })
        })
        .transpose()?;
    let orchestration = pipeline
        .metadata
        .get("orchestration")
        .map(|value| {
            serde_json::from_value::<OrchestrationPolicy>(value.clone().into()).map_err(|error| {
                invalid_pipeline(format!("invalid pipeline orchestration policy: {error}"))
            })
        })
        .transpose()?;
    if let Some(orchestration) = orchestration.as_ref() {
        orchestration
            .validate(
                pipeline
                    .graph
                    .members
                    .iter()
                    .map(|member| member.key.as_str()),
            )
            .map_err(|message| {
                invalid_pipeline(format!("invalid pipeline orchestration policy: {message}"))
            })?;
        if ingress.is_none() {
            return Err(invalid_pipeline(
                "a pipeline orchestration policy requires an ingress policy",
            ));
        }
    }
    if let Some(ingress) = ingress.as_ref() {
        ingress
            .validate_dispatches(orchestration.as_ref())
            .map_err(|message| {
                invalid_pipeline(format!("invalid pipeline ingress policy: {message}"))
            })?;
    }
    Ok(())
}

fn validate_pipeline_identity(pipeline: &Pipeline) -> Result<(), SendableError> {
    let namespace = pipeline
        .namespace
        .as_deref()
        .filter(|namespace| !namespace.trim().is_empty())
        .ok_or_else(|| invalid_pipeline("pipeline namespace is required"))?;
    let key = pipeline
        .key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| invalid_pipeline("pipeline key is required"))?;

    if !namespace.split('.').all(is_identifier) {
        return Err(invalid_pipeline(
            "pipeline namespace must be a dotted REXRAP identifier path",
        ));
    }
    if !is_identifier(key) {
        return Err(invalid_pipeline("pipeline key must be a REXRAP identifier"));
    }
    Ok(())
}

async fn validate_member_workflow_paths<T: DefinitionStore>(
    db: &T,
    pipeline: &Pipeline,
) -> Result<(), SendableError> {
    let workflows = db.fetch_workflows().await?;
    for member in &pipeline.graph.members {
        let workflow = workflows
            .iter()
            .find(|workflow| workflow.id == Some(member.workflow_id))
            .ok_or_else(|| {
                invalid_pipeline(format!(
                    "pipeline member '{}' names an unknown workflow UUID {}",
                    member.key, member.workflow_id
                ))
            })?;
        if workflow.namespace.is_none()
            || workflow.key.is_none()
            || workflow.artifact_path().qualified() != member.key
        {
            return Err(invalid_pipeline(format!(
                "pipeline member '{}' does not match workflow UUID {}",
                member.key, member.workflow_id
            )));
        }
    }
    Ok(())
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn canonical_path(value: &str, kind: &str) -> Result<ArtifactPath, SendableError> {
    let path = ArtifactPath::from_qualified(value);
    if path.namespace.is_none()
        || !path
            .namespace
            .as_deref()
            .is_some_and(|namespace| namespace.split('.').all(is_identifier))
        || !is_identifier(&path.key)
        || path.qualified() != value
    {
        return Err(invalid_pipeline(format!(
            "{kind} '{value}' must be a canonical namespace.key path"
        )));
    }
    Ok(path)
}

fn resolve_workflow_path(
    workflows: &[WorkflowDefinition],
    value: &str,
    kind: &str,
) -> Result<Uuid, SendableError> {
    let path = canonical_path(value, kind)?;
    let candidates = workflows
        .iter()
        .filter_map(|workflow| {
            (workflow.namespace.is_some()
                && workflow.key.is_some()
                && workflow.artifact_path() == path)
                .then_some(workflow.id)
                .flatten()
        })
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [id] => Ok(*id),
        [] => Err(crate::errors::IMPORT_UNKNOWN_PIPELINE_MEMBER.error(value)),
        ids => Err(
            crate::errors::IMPORT_AMBIGUOUS_ARTIFACT_REFERENCE.error(format!(
                "{kind} '{value}' maps to {} workflow UUIDs",
                ids.len()
            )),
        ),
    }
}

fn resolve_pipeline_path(
    pipelines: &[Pipeline],
    value: &str,
    kind: &str,
) -> Result<Uuid, SendableError> {
    let path = canonical_path(value, kind)?;
    let candidates = pipelines
        .iter()
        .filter_map(|pipeline| {
            (pipeline.namespace.is_some()
                && pipeline.key.is_some()
                && pipeline.artifact_path() == path)
                .then_some(pipeline.id)
                .flatten()
        })
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [id] => Ok(*id),
        [] => Err(invalid_pipeline(format!(
            "unknown pipeline source '{value}'"
        ))),
        ids => Err(
            crate::errors::IMPORT_AMBIGUOUS_ARTIFACT_REFERENCE.error(format!(
                "{kind} '{value}' maps to {} pipeline UUIDs",
                ids.len()
            )),
        ),
    }
}

fn resolve_chained_trigger_configuration(
    configuration: &Value,
    workflows: &[WorkflowDefinition],
    pipelines: &[Pipeline],
) -> Result<Value, SendableError> {
    let mut configuration = configuration.clone();
    let object = configuration
        .as_object_mut()
        .ok_or_else(|| invalid_pipeline("pipeline trigger configuration must be an object"))?;
    let workflow = object
        .get("source_workflow")
        .and_then(Value::as_str)
        .map(str::to_string);
    let pipeline = object
        .get("source_pipeline")
        .and_then(Value::as_str)
        .map(str::to_string);
    match (workflow, pipeline) {
        (Some(path), None) => {
            let id = resolve_workflow_path(workflows, &path, "pipeline trigger workflow source")?;
            object.insert("source_workflow_id".into(), Value::String(id.to_string()));
            object.remove("source_pipeline_id");
        }
        (None, Some(path)) => {
            let id = resolve_pipeline_path(pipelines, &path, "pipeline trigger pipeline source")?;
            object.insert("source_pipeline_id".into(), Value::String(id.to_string()));
            object.remove("source_workflow_id");
        }
        _ => {
            return Err(invalid_pipeline(
                "a chained pipeline trigger must declare exactly one canonical source_workflow or source_pipeline",
            ));
        }
    }
    Ok(configuration)
}

/// import a compiled pipeline bundle from a pack. for each pipeline: resolve canonical member paths
/// to ids, upsert the pipeline by its stable `(org, key)` identity, and atomically replace its
/// first-class graph. pack-managed pipelines carry
/// `metadata.managed_by = "rexrap"`; only pipeline start triggers are materialized separately.
pub async fn import_pipeline_bundle_with<T: DefinitionStore + EngineStore + ScheduleStore>(
    db: &T,
    bundle: &PipelineBundle,
    import_org: Option<Uuid>,
) -> Result<Vec<Pipeline>, SendableError> {
    let existing = db.fetch_pipelines().await?;
    let workflows = db.fetch_workflows().await?;
    let mut imported = Vec::with_capacity(bundle.pipelines.len());
    for spec in &bundle.pipelines {
        imported.push(import_pipeline_spec(db, spec, import_org, &existing, &workflows).await?);
    }
    // Pipeline sources can point at another pipeline in the same pack, so materialize triggers
    // only after every graph has received its durable id.
    let pipelines = db.fetch_pipelines().await?;
    for (spec, pipeline) in bundle.pipelines.iter().zip(&imported) {
        let pipeline_id = pipeline
            .id
            .ok_or_else(|| crate::errors::IMPORT_UNKNOWN_PIPELINE_MEMBER.error(&spec.name))?;
        materialize_pipeline_triggers(db, spec, pipeline_id, &workflows, &pipelines).await?;
    }
    Ok(imported)
}

/// Apply one pipeline source document to an existing pipeline. Unlike pack import, this keeps the
/// selected durable identity even when the source changes its namespace or stable key.
pub async fn update_pipeline_from_rexrap<T: DefinitionStore + EngineStore + ScheduleStore>(
    db: &T,
    pipeline_id: Uuid,
    source: &str,
) -> Result<Option<Pipeline>, SendableError> {
    let Some(existing) = db.fetch_pipeline(pipeline_id).await? else {
        return Ok(None);
    };
    let bundle = runinator_rexrap::parse_pipeline_str(source)
        .map_err(|error| invalid_pipeline(error.to_string()))?;
    let [spec] = bundle.pipelines.as_slice() else {
        return Err(invalid_pipeline(
            "pipeline REXRAP source must declare exactly one pipeline",
        ));
    };
    let workflows = db.fetch_workflows().await?;
    let mut pipeline = pipeline_from_spec(spec, existing.org_id, Some(&existing), &workflows)?;
    pipeline.metadata = source_pipeline_metadata(&spec.metadata)?;
    bind_pipeline_ingress_settings(db, &mut pipeline, Some(&existing)).await?;
    validate_pipeline(&pipeline)?;
    let saved = upsert_pipeline(db, &pipeline).await?;
    let pipelines = db.fetch_pipelines().await?;
    let saved_id = saved
        .id
        .ok_or_else(|| invalid_pipeline("saved pipeline is missing its id"))?;
    materialize_pipeline_triggers(db, spec, saved_id, &workflows, &pipelines).await?;
    Ok(Some(saved))
}

/// Render the REXRAP-managed portion of a stored pipeline back to portable source.
pub fn pipeline_to_rexrap(pipeline: &Pipeline, triggers: &[PipelineTrigger]) -> String {
    let mut metadata = pipeline.metadata.clone();
    if let Some(metadata) = metadata.as_object_mut() {
        metadata.remove("managed_by");
        metadata.remove("requires_reimport");
    }
    let triggers = triggers
        .iter()
        .filter(|trigger| {
            trigger
                .metadata
                .pointer("/managed_by")
                .and_then(Value::as_str)
                == Some("rexrap")
        })
        .map(|trigger| {
            let mut configuration = trigger.configuration.clone();
            if trigger.kind == runinator_models::workflows::WorkflowTriggerKind::Chained
                && let Some(configuration) = configuration.as_object_mut()
            {
                configuration.remove("source_workflow_id");
                configuration.remove("source_pipeline_id");
            }
            runinator_models::pipelines::PipelineTriggerSpec {
                kind: trigger.kind.clone(),
                enabled: trigger.enabled,
                configuration,
            }
        })
        .collect();
    let bundle = PipelineBundle {
        pipelines: vec![PipelineSpec {
            name: pipeline.name.clone(),
            key: pipeline.key.clone(),
            namespace: pipeline.namespace.clone(),
            description: pipeline.description.clone(),
            defaults: pipeline.defaults.clone(),
            members: pipeline
                .graph
                .members
                .iter()
                .map(|member| runinator_models::pipelines::PipelineMemberSpec {
                    workspace: member.workspace.clone(),
                    name: member.key.clone(),
                    // Stored members carry their inherited value. Rendering it explicitly is
                    // semantically equivalent and keeps source updates deterministic.
                    failure_mode: Some(member.failure_mode),
                })
                .collect(),
            links: pipeline
                .graph
                .links
                .iter()
                .map(|link| runinator_models::pipelines::PipelineLinkSpec {
                    from: link.from.clone(),
                    to: link.to.clone(),
                    on: link.on,
                    enabled: link.enabled,
                    parameters: link.parameters.clone(),
                })
                .collect(),
            joins: pipeline
                .graph
                .joins
                .values()
                .map(|join| runinator_models::pipelines::PipelineJoinSpec {
                    target: join.target.clone(),
                    mode: join.mode,
                    parameters: join.parameters.clone(),
                })
                .collect(),
            concurrency: pipeline.concurrency,
            metadata,
            triggers,
        }],
    };
    runinator_rexrap::pipeline_to_rexrapp(&bundle)
}

async fn import_pipeline_spec<T: DefinitionStore + EngineStore + ScheduleStore>(
    db: &T,
    spec: &PipelineSpec,
    import_org: Option<Uuid>,
    existing: &[Pipeline],
    workflows: &[WorkflowDefinition],
) -> Result<Pipeline, SendableError> {
    let stable_key = spec
        .key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| invalid_pipeline("pipeline key is required"))?;
    let prior = existing
        .iter()
        .find(|pipeline| pipeline.org_id == import_org && pipeline.artifact_key() == stable_key);
    let mut pipeline = pipeline_from_spec(spec, import_org, prior, workflows)?;
    bind_pipeline_ingress_settings(db, &mut pipeline, prior).await?;
    let saved =
        upsert_pipeline_with_author(db, &pipeline, &RevisionAuthor::system(RevisionSource::Pack))
            .await?;
    Ok(saved)
}

fn pipeline_from_spec(
    spec: &PipelineSpec,
    import_org: Option<Uuid>,
    prior: Option<&Pipeline>,
    workflows: &[WorkflowDefinition],
) -> Result<Pipeline, SendableError> {
    // Resolve each canonical member path to an id; display-name aliases are deliberately not part
    // of this boundary, because a pipeline must survive duplicate workflow labels.
    let mut graph_members = Vec::with_capacity(spec.members.len());
    for member in &spec.members {
        let id = resolve_workflow_path(workflows, &member.name, "pipeline member")?;
        graph_members.push(PipelineMember {
            workspace: member.workspace.clone(),
            key: member.name.clone(),
            workflow_id: id,
            failure_mode: member
                .failure_mode
                .unwrap_or(spec.defaults.default_failure_mode),
        });
    }
    let pipeline = Pipeline {
        id: prior.and_then(|pipeline| pipeline.id),
        name: spec.name.clone(),
        key: spec.key.clone(),
        namespace: spec.namespace.clone(),
        description: spec.description.clone(),
        org_id: import_org,
        // Pack imports reconcile executable definitions, but preserve an operator's live pause.
        enabled: prior.map(|pipeline| pipeline.enabled).unwrap_or(true),
        graph: PipelineGraph {
            version: PIPELINE_GRAPH_VERSION,
            members: graph_members,
            links: spec
                .links
                .iter()
                .map(|link| PipelineLink {
                    id: prior
                        .and_then(|pipeline| {
                            pipeline
                                .graph
                                .links
                                .iter()
                                .find(|prior| prior.from == link.from && prior.to == link.to)
                        })
                        .map(|prior| prior.id)
                        .unwrap_or_else(Uuid::new_v4),
                    from: link.from.clone(),
                    to: link.to.clone(),
                    on: link.on,
                    enabled: link.enabled,
                    parameters: link.parameters.clone(),
                })
                .collect(),
            joins: spec
                .joins
                .iter()
                .map(|join| {
                    (
                        join.target.clone(),
                        PipelineJoin {
                            target: join.target.clone(),
                            mode: join.mode,
                            parameters: join.parameters.clone(),
                        },
                    )
                })
                .collect(),
        },
        concurrency: spec.concurrency,
        defaults: spec.defaults.clone(),
        metadata: imported_pipeline_metadata(&spec.metadata)?,
        created_at: None,
        updated_at: None,
    };
    validate_pipeline(&pipeline)?;
    Ok(pipeline)
}

fn imported_pipeline_metadata(metadata: &Value) -> Result<Value, SendableError> {
    let mut metadata = metadata.clone();
    let object = metadata
        .as_object_mut()
        .ok_or_else(|| invalid_pipeline("pipeline metadata must be an object"))?;
    object.insert("managed_by".into(), Value::String("rexrap".into()));
    object.insert("requires_reimport".into(), Value::Bool(false));
    Ok(metadata)
}

fn source_pipeline_metadata(source: &Value) -> Result<Value, SendableError> {
    imported_pipeline_metadata(source)
}

// realize a pipeline's header triggers as managed `pipeline_triggers`. reconciles idempotently: drop
// this pipeline's prior managed triggers, then insert the current specs. manually-created pipeline
// triggers (no `managed_by == "rexrap"`) are left untouched.
async fn materialize_pipeline_triggers<T: ScheduleStore>(
    db: &T,
    spec: &PipelineSpec,
    pipeline_id: Uuid,
    workflows: &[WorkflowDefinition],
    pipelines: &[Pipeline],
) -> Result<(), SendableError> {
    for existing in db.fetch_pipeline_triggers(pipeline_id).await? {
        let managed = existing
            .metadata
            .pointer("/managed_by")
            .and_then(Value::as_str)
            == Some("rexrap");
        if let (true, Some(trigger_id)) = (managed, existing.id) {
            db.delete_pipeline_trigger(trigger_id).await?;
        }
    }
    for spec_trigger in &spec.triggers {
        let configuration =
            if spec_trigger.kind == runinator_models::workflows::WorkflowTriggerKind::Chained {
                resolve_chained_trigger_configuration(
                    &spec_trigger.configuration,
                    workflows,
                    pipelines,
                )?
            } else {
                spec_trigger.configuration.clone()
            };
        let trigger = PipelineTrigger {
            id: None,
            pipeline_id,
            kind: spec_trigger.kind.clone(),
            enabled: spec_trigger.enabled,
            configuration,
            next_execution: None,
            blackout_start: None,
            blackout_end: None,
            metadata: runinator_models::json!({ "managed_by": "rexrap" }),
            created_at: None,
            updated_at: None,
        };
        db.upsert_pipeline_trigger(&trigger).await?;
    }
    Ok(())
}

pub async fn fetch_pipelines<T: DefinitionStore>(db: &T) -> Result<Vec<Pipeline>, SendableError> {
    db.fetch_pipelines().await
}

pub async fn fetch_pipeline<T: EngineStore>(
    db: &T,
    pipeline_id: Uuid,
) -> Result<Option<Pipeline>, SendableError> {
    db.fetch_pipeline(pipeline_id).await
}

pub async fn delete_pipeline<T: DefinitionStore>(
    db: &T,
    pipeline_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    db.delete_pipeline(pipeline_id).await?;
    Ok(TaskResponse {
        success: true,
        message: "Pipeline deleted".into(),
    })
}

pub async fn set_pipeline_org<T: DefinitionStore>(
    db: &T,
    pipeline_id: Uuid,
    org_id: Option<Uuid>,
) -> Result<(), SendableError> {
    db.set_pipeline_org(pipeline_id, org_id).await
}

// --- pipeline triggers ---

pub async fn upsert_pipeline_trigger<T: DefinitionStore + ScheduleStore>(
    db: &T,
    trigger: &PipelineTrigger,
) -> Result<PipelineTrigger, SendableError> {
    let mut trigger = trigger.clone();
    if trigger.kind == runinator_models::workflows::WorkflowTriggerKind::Cron {
        super::triggers::validate_trigger_schedules(&trigger.configuration)?;
    }
    if trigger.kind == runinator_models::workflows::WorkflowTriggerKind::Chained {
        let workflows = db.fetch_workflows().await?;
        let pipelines = db.fetch_pipelines().await?;
        trigger.configuration =
            resolve_chained_trigger_configuration(&trigger.configuration, &workflows, &pipelines)?;
    }
    db.upsert_pipeline_trigger(&trigger).await
}

pub async fn fetch_pipeline_triggers<T: ScheduleStore>(
    db: &T,
    pipeline_id: Uuid,
) -> Result<Vec<PipelineTrigger>, SendableError> {
    db.fetch_pipeline_triggers(pipeline_id).await
}

pub async fn fetch_pipeline_trigger<T: ScheduleStore>(
    db: &T,
    trigger_id: Uuid,
) -> Result<Option<PipelineTrigger>, SendableError> {
    db.fetch_pipeline_trigger(trigger_id).await
}

pub async fn delete_pipeline_trigger<T: ScheduleStore>(
    db: &T,
    trigger_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    db.delete_pipeline_trigger(trigger_id).await?;
    Ok(TaskResponse {
        success: true,
        message: "Pipeline trigger deleted".into(),
    })
}

// --- pipeline runs ---

/// start a manual pipeline run for a pipeline id (creates the run and its entry members).
pub async fn create_manual_pipeline_run<T: DefinitionStore + EngineStore + WorkflowVmStore>(
    db: &T,
    pipeline_id: Uuid,
    parameters: Value,
    revision: Option<i64>,
    actor_replica_id: Option<Uuid>,
    actor_display_name: Option<String>,
    execution: PipelineExecutionContext,
) -> Result<PipelineRun, SendableError> {
    create_manual_pipeline_run_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        pipeline_id,
        parameters,
        revision,
        actor_replica_id,
        actor_display_name,
        execution,
    )
    .await
}

pub async fn create_manual_pipeline_run_with_cipher<
    T: DefinitionStore + EngineStore + WorkflowVmStore,
>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    pipeline_id: Uuid,
    parameters: Value,
    revision: Option<i64>,
    actor_replica_id: Option<Uuid>,
    actor_display_name: Option<String>,
    execution: PipelineExecutionContext,
) -> Result<PipelineRun, SendableError> {
    let current = db
        .fetch_pipeline(pipeline_id)
        .await?
        .ok_or_else(|| crate::errors::PIPELINE_NOT_FOUND.error(pipeline_id))?;
    if !current.enabled {
        return Err(crate::errors::PIPELINE_DISABLED.error(pipeline_id));
    }
    let pipeline = if let Some(revision) = revision {
        if revision < 1 {
            return Err(invalid_pipeline(
                "pipeline revision must be greater than zero",
            ));
        }
        db.fetch_pipeline_revision(pipeline_id, revision)
            .await?
            .ok_or_else(|| {
                crate::errors::PIPELINE_NOT_FOUND
                    .error(format!("pipeline {pipeline_id} has no revision {revision}"))
            })?
            .to_pipeline(&current)
    } else {
        current
    };
    let provenance = WorkflowRunProvenance {
        source_kind: Some(TriggerSourceKind::Manual),
        actor_type: Some(TriggerActorType::User),
        actor_replica_id,
        actor_display_name,
        request_host: None,
        request_ip: None,
        metadata: Value::Object(Default::default()),
    };
    pipeline_orchestration::create_and_start_pipeline_run_with_cipher(
        cipher, db, &pipeline, parameters, provenance, execution,
    )
    .await
}

/// start a pipeline run from a manual/cron pipeline trigger id.
pub async fn create_pipeline_run_for_trigger<
    T: DefinitionStore + ScheduleStore + EngineStore + WorkflowVmStore,
>(
    db: &T,
    trigger_id: Uuid,
    parameters: Value,
    actor_replica_id: Option<Uuid>,
    actor_display_name: Option<String>,
) -> Result<PipelineRun, SendableError> {
    create_pipeline_run_for_trigger_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        trigger_id,
        parameters,
        actor_replica_id,
        actor_display_name,
    )
    .await
}

pub async fn create_pipeline_run_for_trigger_with_cipher<
    T: DefinitionStore + ScheduleStore + EngineStore + WorkflowVmStore,
>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    trigger_id: Uuid,
    parameters: Value,
    actor_replica_id: Option<Uuid>,
    actor_display_name: Option<String>,
) -> Result<PipelineRun, SendableError> {
    let trigger = db
        .fetch_pipeline_trigger(trigger_id)
        .await?
        .ok_or_else(|| crate::errors::PIPELINE_TRIGGER_NOT_FOUND.error(trigger_id))?;
    let effective =
        if parameters.is_null() || matches!(&parameters, Value::Object(map) if map.is_empty()) {
            trigger
                .configuration
                .get("parameters")
                .cloned()
                .unwrap_or_else(|| Value::Object(Default::default()))
        } else {
            parameters
        };
    create_manual_pipeline_run_with_cipher(
        cipher,
        db,
        trigger.pipeline_id,
        effective,
        None,
        actor_replica_id,
        actor_display_name,
        PipelineExecutionContext::default(),
    )
    .await
}

/// fire due cron pipeline triggers and start each created run's entry members. mirrors the workflow
/// trigger claim wrapper.
pub async fn claim_due_pipeline_trigger_firings<
    T: ScheduleStore + EngineStore + WorkflowVmStore,
>(
    db: &T,
    scheduler_id: String,
    limit: i64,
) -> Result<Vec<PipelineRun>, SendableError> {
    claim_due_pipeline_trigger_firings_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        scheduler_id,
        limit,
    )
    .await
}

pub async fn claim_due_pipeline_trigger_firings_with_cipher<
    T: ScheduleStore + EngineStore + WorkflowVmStore,
>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    scheduler_id: String,
    limit: i64,
) -> Result<Vec<PipelineRun>, SendableError> {
    db.refresh_freeze_windows(Utc::now()).await?;
    let runs = db
        .claim_due_pipeline_trigger_firings(scheduler_id, Utc::now(), limit)
        .await?;
    let mut admitted = Vec::with_capacity(runs.len());
    for run in runs {
        let outcome =
            pipeline_orchestration::start_pipeline_run_with_cipher(cipher, db, &run).await?;
        if outcome != pipeline_orchestration::PipelineStartOutcome::Skipped {
            admitted.push(run);
        }
    }
    Ok(admitted)
}

pub async fn fetch_pipeline_run<T: EngineStore>(
    db: &T,
    pipeline_run_id: Uuid,
) -> Result<Option<PipelineRun>, SendableError> {
    db.fetch_pipeline_run(pipeline_run_id).await
}

/// Apply pipeline graph consequences only after the VM has durably settled a member run. Keeping
/// this dispatch in the engine prevents the pure VM host from depending on pipeline
/// persistence surface.
pub async fn advance_pipeline_from_vm_terminal<T: EngineStore + WorkflowVmStore>(
    db: &T,
    workflow_run_id: Uuid,
) -> Result<(), SendableError> {
    advance_pipeline_from_vm_terminal_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        workflow_run_id,
    )
    .await
}

pub async fn advance_pipeline_from_vm_terminal_with_cipher<T: EngineStore + WorkflowVmStore>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    workflow_run_id: Uuid,
) -> Result<(), SendableError> {
    let Some(run) = db.fetch_workflow_run(workflow_run_id).await? else {
        return Ok(());
    };
    if run.pipeline_run_id.is_some() {
        pipeline_orchestration::settle_pipeline_member_run_with_cipher(cipher, db, &run).await?;
    }
    Ok(())
}

pub async fn fetch_recent_pipeline_runs<T: DefinitionStore>(
    db: &T,
    limit: i64,
) -> Result<Vec<PipelineRun>, SendableError> {
    db.fetch_recent_pipeline_runs(limit).await
}

pub async fn search_pipeline_runs<T: DefinitionStore>(
    db: &T,
    query: RunSearch,
) -> Result<Vec<PipelineRun>, SendableError> {
    db.search_pipeline_runs(query).await
}

/// fetch a pipeline run together with the member workflow runs it started.
pub async fn fetch_pipeline_run_detail<T: EngineStore>(
    db: &T,
    pipeline_run_id: Uuid,
) -> Result<Option<PipelineRunDetail>, SendableError> {
    let Some(run) = db.fetch_pipeline_run(pipeline_run_id).await? else {
        return Ok(None);
    };
    let members = db
        .fetch_workflow_runs_for_pipeline_run(pipeline_run_id)
        .await?;
    let attempts = db.fetch_pipeline_member_attempts(pipeline_run_id).await?;
    let latest = |key: &str| {
        attempts
            .iter()
            .filter(|attempt| attempt.member_key == key)
            .max_by_key(|attempt| attempt.attempt)
    };
    let edges = run.pipeline_snapshot.as_ref().map(|pipeline| pipeline.graph.links.iter().map(|link| {
        let source = latest(&link.from);
        let target = latest(&link.to);
        let stopped = source.is_some_and(|attempt| {
            matches!(attempt.status, runinator_models::pipelines::PipelineMemberAttemptStatus::Failed | runinator_models::pipelines::PipelineMemberAttemptStatus::TimedOut)
                && pipeline.graph.members.iter().find(|member| member.key == link.from)
                    .is_some_and(|member| member.failure_mode == runinator_models::pipelines::PipelineMemberFailureMode::Stop)
        });
        let state = match source {
            None => "pending",
            Some(source) if !source.status.is_terminal() => "pending",
            Some(_) if stopped => "skipped",
            Some(source) if match link.on {
                runinator_models::pipelines::PipelineLinkSelector::Success => source.status == runinator_models::pipelines::PipelineMemberAttemptStatus::Succeeded,
                runinator_models::pipelines::PipelineLinkSelector::Failure => matches!(source.status, runinator_models::pipelines::PipelineMemberAttemptStatus::Failed | runinator_models::pipelines::PipelineMemberAttemptStatus::TimedOut),
                runinator_models::pipelines::PipelineLinkSelector::Complete => source.status != runinator_models::pipelines::PipelineMemberAttemptStatus::Skipped,
            } => if target.is_some_and(|target| !target.status.is_terminal()) { "active" } else { "satisfied" },
            Some(_) => "skipped",
        };
        PipelineRunEdgeState { link_id: link.id, state: state.into() }
    }).collect()).unwrap_or_default();
    let joins = run.pipeline_snapshot.as_ref().map(|pipeline| pipeline.graph.joins.values().map(|join| {
        let inbound = pipeline.graph.links.iter().filter(|link| link.enabled && link.to == join.target).collect::<Vec<_>>();
        let satisfied = inbound.iter().filter(|link| latest(&link.from).is_some_and(|attempt| {
            let stopped = matches!(attempt.status, runinator_models::pipelines::PipelineMemberAttemptStatus::Failed | runinator_models::pipelines::PipelineMemberAttemptStatus::TimedOut)
                && pipeline.graph.members.iter().find(|member| member.key == link.from)
                    .is_some_and(|member| member.failure_mode == runinator_models::pipelines::PipelineMemberFailureMode::Stop);
            !stopped && match link.on {
            runinator_models::pipelines::PipelineLinkSelector::Success => attempt.status == runinator_models::pipelines::PipelineMemberAttemptStatus::Succeeded,
            runinator_models::pipelines::PipelineLinkSelector::Failure => matches!(attempt.status, runinator_models::pipelines::PipelineMemberAttemptStatus::Failed | runinator_models::pipelines::PipelineMemberAttemptStatus::TimedOut),
            runinator_models::pipelines::PipelineLinkSelector::Complete => attempt.status.is_terminal() && attempt.status != runinator_models::pipelines::PipelineMemberAttemptStatus::Skipped,
        }})).count();
        let terminal = inbound.iter().filter(|link| latest(&link.from).is_some_and(|attempt| attempt.status.is_terminal())).count();
        let target = latest(&join.target);
        let ready = match join.mode { runinator_models::pipelines::PipelineJoinMode::All => satisfied == inbound.len(), _ => satisfied > 0 };
        let state = if target.is_some_and(|attempt| !attempt.status.is_terminal()) { "active" }
            else if target.is_some() || ready { "satisfied" }
            else if terminal == inbound.len() { "skipped" } else { "pending" };
        PipelineRunJoinState { target: join.target.clone(), mode: join.mode, state: state.into(), satisfied_inputs: satisfied, total_inputs: inbound.len() }
    }).collect()).unwrap_or_default();
    Ok(Some(PipelineRunDetail {
        run,
        members,
        attempts,
        edges,
        joins,
    }))
}

pub async fn fetch_pipeline_runs_for_pipeline<T: DefinitionStore>(
    db: &T,
    pipeline_id: Uuid,
) -> Result<Vec<PipelineRun>, SendableError> {
    db.fetch_pipeline_runs_for_pipeline(pipeline_id).await
}

pub async fn delete_pipeline_run<T: DefinitionStore>(
    db: &T,
    pipeline_run_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    db.delete_pipeline_run(pipeline_run_id).await?;
    Ok(TaskResponse {
        success: true,
        message: "Pipeline run deleted".into(),
    })
}

/// cancel a pipeline run and every active member workflow run it owns.
pub async fn cancel_pipeline_run<T: EngineStore + WorkflowVmStore>(
    db: &T,
    broker: &dyn runinator_broker_core::Broker,
    pipeline_run_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    for member in db
        .fetch_workflow_runs_for_pipeline_run(pipeline_run_id)
        .await?
    {
        if member.status.is_active() {
            super::cancel_workflow_run(db, broker, member.id).await?;
        }
    }
    for attempt in db.fetch_pipeline_member_attempts(pipeline_run_id).await? {
        if attempt.status.is_terminal() {
            continue;
        }

        db.update_pipeline_member_attempt(
            attempt.id,
            runinator_models::pipelines::PipelineMemberAttemptStatus::Canceled,
            attempt.result,
            Some("Pipeline run canceled".into()),
        )
        .await?;
    }
    db.update_pipeline_run_status(
        pipeline_run_id,
        WorkflowStatus::Canceled,
        None,
        Some("Pipeline run canceled".into()),
    )
    .await?;
    Ok(TaskResponse {
        success: true,
        message: "Pipeline run canceled".into(),
    })
}

pub async fn pause_pipeline_run<T: EngineStore + WorkflowVmStore>(
    db: &T,
    pipeline_run_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    let Some(run) = db.fetch_pipeline_run(pipeline_run_id).await? else {
        return Err(crate::errors::PIPELINE_PAUSE_NOT_FOUND.error(pipeline_run_id));
    };
    if run.status.is_terminal() {
        return Ok(TaskResponse {
            success: true,
            message: format!("Pipeline run {pipeline_run_id} is already terminal"),
        });
    }
    for member in db
        .fetch_workflow_runs_for_pipeline_run(pipeline_run_id)
        .await?
    {
        if member.status.is_active() {
            super::pause_workflow_run(db, member.id).await?;
        }
    }
    let mut state = run.state;
    if let Some(object) = state.as_object_mut() {
        object.insert(
            "control".into(),
            runinator_models::json!({ "pause_requested": true }),
        );
    }
    db.update_pipeline_run_status(
        pipeline_run_id,
        WorkflowStatus::Paused,
        Some(state),
        Some("Pipeline run paused".into()),
    )
    .await?;
    Ok(TaskResponse {
        success: true,
        message: format!("Pipeline run {pipeline_run_id} paused"),
    })
}

pub async fn resume_pipeline_run<T: EngineStore + WorkflowVmStore>(
    db: &T,
    pipeline_run_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    resume_pipeline_run_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        pipeline_run_id,
    )
    .await
}

pub async fn resume_pipeline_run_with_cipher<T: EngineStore + WorkflowVmStore>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    pipeline_run_id: Uuid,
) -> Result<TaskResponse, SendableError> {
    let Some(run) = db.fetch_pipeline_run(pipeline_run_id).await? else {
        return Err(crate::errors::PIPELINE_RESUME_NOT_FOUND.error(pipeline_run_id));
    };
    if run.status.is_terminal() {
        return Ok(TaskResponse {
            success: true,
            message: format!("Pipeline run {pipeline_run_id} is already terminal"),
        });
    }
    for member in db
        .fetch_workflow_runs_for_pipeline_run(pipeline_run_id)
        .await?
    {
        if member.status.is_active() {
            super::resume_workflow_run(db, member.id).await?;
        }
    }
    pipeline_orchestration::resume_pipeline_run_with_cipher(cipher, db, pipeline_run_id).await?;
    Ok(TaskResponse {
        success: true,
        message: format!("Pipeline run {pipeline_run_id} resumed"),
    })
}

/// resolve a pipeline run's pending inquiry (a member with `Inquire` failure mode paused it).
/// `continue_pipeline` fires the failed member's onward pipeline links and resumes; `false` aborts
/// (settles the pipeline run `failed` now).
pub async fn resolve_pipeline_run_inquiry<T: EngineStore + WorkflowVmStore>(
    db: &T,
    pipeline_run_id: Uuid,
    continue_pipeline: bool,
    resolved_by: Option<String>,
    message: Option<String>,
) -> Result<PipelineRun, SendableError> {
    resolve_pipeline_run_inquiry_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        pipeline_run_id,
        continue_pipeline,
        resolved_by,
        message,
    )
    .await
}

pub async fn resolve_pipeline_run_inquiry_with_cipher<T: EngineStore + WorkflowVmStore>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    pipeline_run_id: Uuid,
    continue_pipeline: bool,
    resolved_by: Option<String>,
    message: Option<String>,
) -> Result<PipelineRun, SendableError> {
    let decision = if continue_pipeline {
        pipeline_orchestration::PipelineInquiryDecision::Continue
    } else {
        pipeline_orchestration::PipelineInquiryDecision::Abort
    };
    pipeline_orchestration::resolve_pipeline_run_inquiry_with_cipher(
        cipher,
        db,
        pipeline_run_id,
        decision,
        resolved_by,
        message,
    )
    .await
}

pub async fn retry_pipeline_run_member<T: EngineStore + WorkflowVmStore>(
    db: &T,
    pipeline_run_id: Uuid,
    member_key: String,
    parameter_override: Value,
) -> Result<runinator_models::pipelines::PipelineMemberAttempt, SendableError> {
    retry_pipeline_run_member_with_cipher(
        &runinator_secrets::secret_cipher::SecretCipher::process_default(),
        db,
        pipeline_run_id,
        member_key,
        parameter_override,
    )
    .await
}

pub async fn retry_pipeline_run_member_with_cipher<T: EngineStore + WorkflowVmStore>(
    cipher: &runinator_secrets::secret_cipher::SecretCipher,
    db: &T,
    pipeline_run_id: Uuid,
    member_key: String,
    parameter_override: Value,
) -> Result<runinator_models::pipelines::PipelineMemberAttempt, SendableError> {
    pipeline_orchestration::retry_pipeline_member_with_cipher(
        cipher,
        db,
        pipeline_run_id,
        &member_key,
        parameter_override,
    )
    .await
}
