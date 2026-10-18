//! one walk over every visible cron trigger, shared by the schedule list and the calendar export.

#[allow(unused_imports)]
use super::*;

use std::collections::HashSet;

use runinator_models::schedules::ScheduleEntry;
use runinator_models::schedules::ScheduledTrigger;
use runinator_models::value::Value;
use runinator_models::workflows::WorkflowDefinition;
use runinator_models::workflows::WorkflowTrigger;

/// resolve the requested scope, authorize it, and list the cron schedules the caller can view.
pub(super) async fn visible_schedule_entries<
    T: AuthorizationStore + EngineStore + DefinitionStore + ScheduleStore,
>(
    db: &T,
    service: &SchedulingOperations<T>,
    ctx: &AuthContext,
    requested: CalendarScope,
    org_id: Option<Uuid>,
) -> Result<(Vec<ScheduleEntry>, CalendarScope), Response> {
    let requested_org = match requested {
        CalendarScope::Organization => org_id.or(ctx.org_id),
        CalendarScope::Platform | CalendarScope::User => None,
    };
    let effective_scope = match (requested, requested_org) {
        (CalendarScope::Organization, None) => CalendarScope::Platform,
        (scope, _) => scope,
    };
    let scope = match effective_scope {
        CalendarScope::Platform => ScopeRef::PLATFORM,
        CalendarScope::Organization => requested_org
            .and_then(|id| ScopeRef::new(ScopeKind::Organization, Some(id)))
            .unwrap_or(ScopeRef::PLATFORM),
        CalendarScope::User => ctx
            .principal_id
            .and_then(|id| ScopeRef::new(ScopeKind::User, Some(id)))
            .unwrap_or_else(|| ctx.selected_scope()),
    };
    if !matches!(effective_scope, CalendarScope::User)
        && let Err(reply) = ctx.require_scope_action(Action::View, scope)
    {
        return Err(reply.into_reply().into_response());
    }

    let checker = AuthzChecker::new(db, ctx);
    let visible_workflows = checker
        .visible_workflow_ids()
        .await
        .map_err(IntoResponse::into_response)?;
    let visible_pipelines = checker
        .visible_resource_ids(ResourceType::Pipeline)
        .await
        .map_err(IntoResponse::into_response)?;
    let workflows = service
        .workflows()
        .await
        .map_err(|error| api_error(error.to_string()).into_response())?;
    let pipelines = service
        .pipelines()
        .await
        .map_err(|error| api_error(error.to_string()).into_response())?;

    let mut entries = Vec::new();
    for workflow in workflows {
        let Some(workflow_id) = workflow.id else {
            continue;
        };
        if !is_visible(visible_workflows.as_ref(), workflow_id)
            || requested_org.is_some_and(|id| workflow.org_id != Some(id))
        {
            continue;
        }
        let triggers = service
            .list_workflow_triggers(workflow_id)
            .await
            .map_err(|error| api_error(error.to_string()).into_response())?;
        for trigger in triggers
            .into_iter()
            .filter(|trigger| trigger.kind == WorkflowTriggerKind::Cron)
        {
            let Some((schedule, exclusions)) = entry_schedules(
                &trigger.configuration,
                trigger.blackout_start.zip(trigger.blackout_end),
                trigger.id,
            ) else {
                continue;
            };
            entries.push(ScheduleEntry {
                owner_name: workflow.name.clone(),
                namespace: workflow.namespace.clone(),
                org_id: workflow.org_id,
                schedule,
                exclusions,
                declared_in_source: is_declared(&trigger.metadata),
                declaration_index: declaration_index(&workflow, &trigger),
                owner: ScheduledTrigger::Workflow(trigger),
            });
        }
    }
    for pipeline in pipelines {
        let Some(pipeline_id) = pipeline.id else {
            continue;
        };
        if !is_visible(visible_pipelines.as_ref(), pipeline_id)
            || requested_org.is_some_and(|id| pipeline.org_id != Some(id))
        {
            continue;
        }
        let triggers = service
            .list_pipeline_triggers(pipeline_id)
            .await
            .map_err(|error| api_error(error.to_string()).into_response())?;
        for trigger in triggers
            .into_iter()
            .filter(|trigger| trigger.kind == WorkflowTriggerKind::Cron)
        {
            let Some((schedule, exclusions)) = entry_schedules(
                &trigger.configuration,
                trigger.blackout_start.zip(trigger.blackout_end),
                trigger.id,
            ) else {
                continue;
            };
            entries.push(ScheduleEntry {
                owner_name: pipeline.name.clone(),
                namespace: pipeline.namespace.clone(),
                org_id: pipeline.org_id,
                schedule,
                exclusions,
                // pipeline source is rendered from its trigger rows, so a row edit is the source.
                declared_in_source: false,
                declaration_index: None,
                owner: ScheduledTrigger::Pipeline(trigger),
            });
        }
    }
    Ok((entries, effective_scope))
}

fn is_visible(visible: Option<&HashSet<Uuid>>, id: Uuid) -> bool {
    visible.is_none_or(|ids| ids.contains(&id))
}

// one malformed trigger must not hide every other schedule from the list or the calendar.
fn entry_schedules(
    configuration: &Value,
    legacy_blackout: Option<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)>,
    trigger_id: Option<Uuid>,
) -> Option<(ScheduleSpec, Vec<ScheduleSpec>)> {
    match calendar_schedules(configuration, legacy_blackout) {
        Ok(value) => Some(value),
        Err(error) => {
            log::warn!("skipping unreadable schedule on trigger {trigger_id:?}: {error}");
            None
        }
    }
}

pub(super) fn is_declared(metadata: &Value) -> bool {
    metadata.pointer("/managed_by").and_then(Value::as_str) == Some("rexrap")
}

/// find the `definition.metadata.triggers` entry a materialized trigger came from. triggers
/// materialized before the index was recorded fall back to the one cron declaration whose
/// schedule matches; ambiguous or pipeline-owned rows resolve to none.
pub(super) fn declaration_index(
    workflow: &WorkflowDefinition,
    trigger: &WorkflowTrigger,
) -> Option<usize> {
    if !is_declared(&trigger.metadata) || trigger.configuration.pointer("/pipeline_id").is_some() {
        return None;
    }
    let specs = workflow
        .definition
        .metadata
        .pointer("/triggers")
        .and_then(Value::as_array)?;
    if let Some(index) = trigger
        .metadata
        .pointer("/declaration_index")
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < specs.len())
    {
        return Some(index);
    }
    let mut matches = specs.iter().enumerate().filter(|(_, spec)| {
        spec.get("kind").and_then(Value::as_str).unwrap_or("cron") == "cron"
            && spec.get("cron") == trigger.configuration.get("cron")
            && spec.get("schedule") == trigger.configuration.get("schedule")
    });
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}

#[cfg(test)]
#[path = "schedule_listing_tests.rs"]
mod tests;
