#[allow(unused_imports)]
use super::*;

/// Coordinates function invocation persistence, control publication, and UI invalidation.
#[derive(Clone)]
pub struct PackageInvocations<T> {
    pub(super) store: Arc<T>,
    cipher: runinator_secrets::secret_cipher::SecretCipher,
    pub(super) broker: Arc<dyn Broker>,
    pub(super) events: UiEventPublisher,
    pub(super) signals: Option<EmbeddedEngineSignals>,
}

impl<T> PackageInvocations<T> {
    pub fn new(
        store: Arc<T>,
        broker: Arc<dyn Broker>,
        events: UiEventPublisher,
        signals: Option<EmbeddedEngineSignals>,
    ) -> Self {
        Self {
            store,
            cipher: runinator_secrets::secret_cipher::SecretCipher::process_default(),
            broker,
            events,
            signals,
        }
    }

    pub fn with_cipher(mut self, cipher: runinator_secrets::secret_cipher::SecretCipher) -> Self {
        self.cipher = cipher;
        self
    }

    pub(super) fn nudge_workflow_vm(&self) {
        if let Some(signals) = &self.signals {
            signals.nudge_workflow_vm();
        }
    }

    pub(super) async fn publish_run_changed(&self, run_id: Uuid)
    where
        T: EngineStore,
    {
        let org_id = repository::org_id_for_workflow_run(self.store.as_ref(), run_id).await;
        emit_workflow_run(&self.events, run_id, org_id);
    }
}

impl<T: DefinitionStore + DeliveryStore + PackageStore + EngineStore + WorkflowVmStore>
    PackageInvocations<T>
{
    pub async fn fetch_package(
        &self,
        org_id: Option<Uuid>,
        namespace: Option<&str>,
        name: &str,
    ) -> Result<Option<CodePackage>, SendableError> {
        Ok(
            repository::packages::fetch_package_detail(
                self.store.as_ref(),
                org_id,
                namespace,
                name,
            )
            .await?
            .map(|detail| detail.package),
        )
    }

    pub async fn resolve_export(
        &self,
        package: CodePackage,
        reference: &PackageVersionRef,
        export_name: &str,
    ) -> Result<Option<ResolvedPackageInvocation>, SendableError> {
        let (version, export) = repository::packages::resolve_export(
            self.store.as_ref(),
            &package,
            reference,
            export_name,
        )
        .await?;
        let adapter =
            repository::package_adapters::fetch_adapter_workflow(self.store.as_ref(), export.id)
                .await?;
        let Some(adapter) = adapter else {
            return Ok(None);
        };
        Ok(Some(ResolvedPackageInvocation {
            version,
            export,
            workflow_id: adapter.workflow_id,
        }))
    }

    pub async fn fetch_idempotency(
        &self,
        scope: String,
        key: String,
    ) -> Result<Option<Value>, SendableError> {
        repository::fetch_idempotency_key(self.store.as_ref(), scope, key).await
    }

    pub async fn put_idempotency(
        &self,
        scope: String,
        key: String,
        result: Value,
    ) -> Result<Value, SendableError> {
        repository::put_idempotency_key(self.store.as_ref(), scope, key, result).await
    }

    pub async fn start(
        &self,
        workflow_id: Uuid,
        input: Value,
        name: Option<String>,
        provenance: WorkflowRunProvenance,
    ) -> Result<WorkflowRun, SendableError> {
        let run = repository::create_workflow_run_with_cipher(
            &self.cipher,
            self.store.as_ref(),
            workflow_id,
            input,
            false,
            name,
            provenance,
        )
        .await?;
        self.publish_run_changed(run.id).await;
        self.nudge_workflow_vm();
        Ok(run)
    }

    pub async fn fetch_run(&self, run_id: Uuid) -> Result<Option<WorkflowRun>, SendableError> {
        repository::fetch_workflow_run(self.store.as_ref(), run_id).await
    }

    pub async fn cancel(&self, run_id: Uuid) -> Result<(), SendableError> {
        repository::cancel_workflow_run(self.store.as_ref(), self.broker.as_ref(), run_id).await?;
        self.publish_run_changed(run_id).await;
        self.nudge_workflow_vm();
        Ok(())
    }
}
