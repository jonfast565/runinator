//! application service for workflow-definition mutations.
//!
//! A transport authorizes the actor and translates its request; this service performs the
//! definition operation and emits the corresponding broker-backed invalidation only after the
//! durable change succeeds.

use std::sync::Arc;

use runinator_broker_core::{UiEventPublisher, emit_workflows_changed};
use runinator_models::revisions::RevisionAuthor;
use runinator_models::semver::SemVerBump;
use runinator_models::web::TaskResponse;
use runinator_models::workflows::WorkflowBundle;
use runinator_models::workflows::WorkflowDefinition;
use runinator_models::workflows::WorkflowRun;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{
        DefinitionStore, ExecutionProfileStore, FunctionStore, NotificationStore, ScheduleStore,
        WorkflowVmStore,
    },
};
use uuid::Uuid;

use crate::repository;

/// Coordinates authoring mutations and their UI invalidation.
#[derive(Clone)]
pub struct WorkflowAuthoring<T> {
    store: Arc<T>,
    cipher: runinator_secrets::secret_cipher::SecretCipher,
    events: UiEventPublisher,
}

impl<T> WorkflowAuthoring<T> {
    pub fn with_cipher(mut self, cipher: runinator_secrets::secret_cipher::SecretCipher) -> Self {
        self.cipher = cipher;
        self
    }

    pub fn new(store: Arc<T>, events: UiEventPublisher) -> Self {
        Self {
            store,
            events,
            cipher: runinator_secrets::secret_cipher::SecretCipher::process_default(),
        }
    }

    fn publish_changed(&self, org_id: Option<Uuid>) {
        emit_workflows_changed(&self.events, org_id);
    }

    pub fn dependency_refs(
        &self,
        workflow: &WorkflowDefinition,
    ) -> Vec<(runinator_models::auth::ResourceType, Uuid)> {
        repository::workflow_dependency_refs(workflow)
    }
}

impl<T: DefinitionStore + EngineStore + FunctionStore + NotificationStore + ScheduleStore>
    WorkflowAuthoring<T>
{
    /// Validate and persist an authored workflow, recording its revision through the repository
    /// chokepoint before publishing an invalidation.
    pub async fn save(
        &self,
        workflow: &WorkflowDefinition,
        author: &RevisionAuthor,
    ) -> Result<WorkflowDefinition, SendableError>
    where
        T: ExecutionProfileStore,
    {
        let saved = repository::upsert_workflow_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow,
            author,
        )
        .await?;
        self.publish_changed(saved.org_id);
        Ok(saved)
    }

    pub async fn prepare(
        &self,
        workflow: &WorkflowDefinition,
    ) -> Result<WorkflowDefinition, SendableError>
    where
        T: ExecutionProfileStore,
    {
        repository::prepare_workflow_for_save(self.store.as_ref(), workflow).await
    }

    pub async fn save_prepared(
        &self,
        workflow: &WorkflowDefinition,
        author: &RevisionAuthor,
    ) -> Result<WorkflowDefinition, SendableError> {
        let known_subflows = workflow.id.into_iter().collect();
        let saved = repository::upsert_prepared_workflow_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow,
            &known_subflows,
            author,
        )
        .await?;
        self.publish_changed(saved.org_id);
        Ok(saved)
    }

    pub async fn contract_impact(
        &self,
        workflow: &WorkflowDefinition,
    ) -> Result<runinator_models::workflow_contracts::WorkflowContractImpact, SendableError> {
        repository::workflow_contract_impact(self.store.as_ref(), workflow).await
    }

    pub async fn validate(
        &self,
        workflow: &WorkflowDefinition,
    ) -> Result<WorkflowDefinition, SendableError> {
        repository::validate_workflow_definition_with_catalog_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow,
        )
        .await
    }

    /// Import a compiled definition bundle and invalidate the effective authoring scope only once
    /// the complete bundle has been accepted.
    pub async fn import(
        &self,
        bundle: WorkflowBundle,
        overwrite: bool,
        fallback_org_id: Option<Uuid>,
    ) -> Result<WorkflowBundle, SendableError>
    where
        T: ExecutionProfileStore,
    {
        let imported = repository::import_workflow_bundle_with_options_and_cipher(
            &self.cipher,
            self.store.as_ref(),
            bundle,
            overwrite,
        )
        .await?;
        let org_id = imported
            .workflows
            .first()
            .and_then(|workflow| workflow.org_id)
            .or(fallback_org_id);
        self.publish_changed(org_id);
        Ok(imported)
    }

    pub async fn restore_revision(
        &self,
        workflow_id: Uuid,
        revision: i64,
        author: &RevisionAuthor,
    ) -> Result<WorkflowDefinition, SendableError>
    where
        T: ExecutionProfileStore,
    {
        let restored = repository::restore_workflow_revision_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow_id,
            revision,
            author,
        )
        .await?;
        self.publish_changed(restored.org_id);
        Ok(restored)
    }

    pub async fn duplicate(
        &self,
        workflow_id: Uuid,
        bump: SemVerBump,
        author: &RevisionAuthor,
        fallback_org_id: Option<Uuid>,
    ) -> Result<WorkflowDefinition, SendableError>
    where
        T: ExecutionProfileStore,
    {
        let copy = repository::duplicate_workflow_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow_id,
            bump,
            author,
        )
        .await?;
        self.publish_changed(copy.org_id.or(fallback_org_id));
        Ok(copy)
    }

    pub async fn delete(&self, workflow_id: Uuid) -> Result<TaskResponse, SendableError> {
        let org_id = repository::fetch_workflow(self.store.as_ref(), workflow_id)
            .await?
            .and_then(|workflow| workflow.org_id);
        let response = repository::delete_workflow(self.store.as_ref(), workflow_id).await?;
        self.publish_changed(org_id);
        Ok(response)
    }

    pub async fn fetch(
        &self,
        workflow_id: Uuid,
    ) -> Result<Option<WorkflowDefinition>, SendableError> {
        repository::fetch_workflow(self.store.as_ref(), workflow_id).await
    }

    pub async fn fetch_by_name(
        &self,
        name: String,
    ) -> Result<Option<WorkflowDefinition>, SendableError> {
        repository::fetch_workflow_by_name(self.store.as_ref(), name).await
    }

    pub async fn workflow_run(&self, run_id: Uuid) -> Result<Option<WorkflowRun>, SendableError> {
        repository::fetch_workflow_run(self.store.as_ref(), run_id).await
    }

    pub async fn list(&self) -> Result<Vec<WorkflowDefinition>, SendableError> {
        repository::fetch_workflows(self.store.as_ref()).await
    }

    pub async fn export(&self, workflow_id: Option<Uuid>) -> Result<WorkflowBundle, SendableError> {
        repository::export_workflow_bundle(self.store.as_ref(), workflow_id).await
    }

    pub async fn revisions(
        &self,
        workflow_id: Uuid,
        limit: i64,
    ) -> Result<Vec<runinator_models::revisions::WorkflowRevision>, SendableError> {
        repository::fetch_workflow_revisions(self.store.as_ref(), workflow_id, limit).await
    }

    pub async fn revision(
        &self,
        workflow_id: Uuid,
        revision: i64,
    ) -> Result<Option<runinator_models::revisions::WorkflowRevision>, SendableError> {
        repository::fetch_workflow_revision(self.store.as_ref(), workflow_id, revision).await
    }
}

impl<
    T: DefinitionStore
        + EngineStore
        + FunctionStore
        + NotificationStore
        + ScheduleStore
        + WorkflowVmStore,
> WorkflowAuthoring<T>
{
    /// Run a dry simulation against live config and optional recorded effect outcomes.
    pub async fn simulate(
        &self,
        workflow: &WorkflowDefinition,
        inputs: runinator_models::value::Value,
        replay_run: Option<Uuid>,
    ) -> Result<runinator_workflows::SimulationRun, SendableError> {
        crate::simulate::simulate_run_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow,
            inputs,
            replay_run,
        )
        .await
    }
}
