//! application service for packaged-function metadata and content-addressed artifacts.
//!
//! The service keeps function-package persistence and artifact access behind an engine boundary;
//! transports supply authorization before calling it.

use std::sync::Arc;

use runinator_blob_core::BlobStore;
use runinator_models::packages::CodePackage;
use runinator_models::packages::NewPackageVersion;
use runinator_models::packages::PackageAlias;
use runinator_models::packages::PackageArtifact;
use runinator_models::packages::PackageCatalogEntry;
use runinator_models::packages::PackageDetail;
use runinator_models::packages::PackageInvocationTarget;
use runinator_models::packages::PackageVersion;
use runinator_models::packages::PackageVersionRef;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, ExecutionProfileStore, PackageStore},
};
use uuid::Uuid;

use crate::repository;

/// Provides packaged-function operations for transport adapters.
#[derive(Clone)]
pub struct CodePackages<T> {
    store: Arc<T>,
    blobs: Arc<dyn BlobStore>,
}

impl<T> CodePackages<T> {
    pub async fn regenerate_schema(
        request: runinator_models::packages::PackageSchemaRequest,
    ) -> Result<runinator_models::packages::PackageSchemaResult, SendableError> {
        let cancellation = super::schema_cancellation::SchemaCancellation(
            runinator_platform::cancellation_token::CancellationToken::new(),
        );
        let python = request
            .manifest
            .pointer("/runtime/runtime")
            .and_then(runinator_models::value::Value::as_str)
            .and_then(|runtime| runinator_package_runtime::adapter_for(runtime).ok())
            .is_some_and(|(adapter, _)| adapter.family() == "python");
        let token = cancellation.0.clone();
        let manifest = tokio::task::spawn_blocking(move || {
            runinator_package_runtime::regenerate_package_schema(&request, &token)
        })
        .await
        .map_err(|error| {
            runinator_package_runtime::errors::INVALID_OUTPUT.error(error.to_string())
        })??;
        runinator_models::packages::NewPackageVersion::from_manifest(
            manifest.clone(),
            format!("sha256:{}", "0".repeat(64)),
        )
        .map_err(|error| {
            runinator_package_runtime::errors::INVALID_REQUEST.error(error.to_string())
        })?;
        Ok(runinator_models::packages::PackageSchemaResult {
            manifest,
            sdk_sources: if python {
                runinator_package_sdk::PYTHON_FILES
                    .iter()
                    .map(|(path, bytes)| {
                        (
                            path.to_string(),
                            String::from_utf8_lossy(bytes).into_owned(),
                        )
                    })
                    .collect()
            } else {
                Default::default()
            },
        })
    }

    pub fn new(store: Arc<T>, blobs: Arc<dyn BlobStore>) -> Self {
        Self { store, blobs }
    }
}

impl<T: PackageStore + DefinitionStore + EngineStore> CodePackages<T> {
    /// Install immutable built-in source releases without moving an operator's promoted alias.
    pub async fn bootstrap(&self) -> Result<(), SendableError>
    where
        T: ExecutionProfileStore,
    {
        self.store.prepare_package_cutover().await?;
        for bundled in runinator_builtin_packages::PACKAGES {
            let manifest = serde_json::from_str(bundled.manifest)?;
            let mut request =
                NewPackageVersion::from_manifest(manifest, bundled.digest.to_owned())?;
            let existing = self
                .store
                .fetch_package(
                    None,
                    request.package.namespace.as_deref(),
                    &request.package.name,
                )
                .await?;
            if let Some(package) = &existing {
                if package.archived_at.is_some() {
                    repository::packages::sync_provider_catalog(self.store.as_ref(), package.id)
                        .await?;
                    continue;
                }
                let versions = self.store.fetch_package_versions(package.id).await?;
                if versions
                    .iter()
                    .any(|version| version.artifact_digest == bundled.digest)
                {
                    repository::packages::sync_provider_catalog(self.store.as_ref(), package.id)
                        .await?;
                    repository::package_adapters::sync_adapter_workflows(
                        self.store.as_ref(),
                        package.id,
                    )
                    .await?;
                    continue;
                }
                request.alias = None;
            }
            self.put_artifact_if_absent(bundled.digest, bundled.archive.to_vec())
                .await?;
            self.publish(&request).await?;
        }
        let catalog = self.catalog().await?;
        self.store.complete_package_cutover(&catalog).await?;
        Ok(())
    }

    pub async fn list(&self) -> Result<Vec<CodePackage>, SendableError> {
        repository::packages::fetch_packages(self.store.as_ref()).await
    }

    pub async fn catalog(&self) -> Result<Vec<PackageCatalogEntry>, SendableError> {
        repository::packages::fetch_catalog(self.store.as_ref()).await
    }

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

    pub async fn fetch_package_detail(
        &self,
        org_id: Option<Uuid>,
        namespace: Option<&str>,
        name: &str,
    ) -> Result<Option<PackageDetail>, SendableError> {
        repository::packages::fetch_package_detail(self.store.as_ref(), org_id, namespace, name)
            .await
    }

    pub async fn publish(
        &self,
        request: &NewPackageVersion,
    ) -> Result<PackageVersion, SendableError>
    where
        T: ExecutionProfileStore,
    {
        repository::packages::publish_version(self.store.as_ref(), request).await
    }

    pub async fn archive(&self, package_id: Uuid) -> Result<bool, SendableError> {
        repository::packages::delete_package(self.store.as_ref(), package_id).await
    }

    pub async fn move_package(
        &self,
        package_id: Uuid,
        namespace: Option<String>,
        name: String,
    ) -> Result<Option<CodePackage>, SendableError> {
        repository::packages::move_package(self.store.as_ref(), package_id, namespace, name).await
    }

    pub async fn restore(&self, package_id: Uuid) -> Result<bool, SendableError>
    where
        T: ExecutionProfileStore,
    {
        repository::packages::restore_package(self.store.as_ref(), package_id).await
    }

    pub async fn set_alias(
        &self,
        package_id: Uuid,
        alias: &str,
        target: &PackageVersionRef,
    ) -> Result<PackageAlias, SendableError> {
        repository::packages::set_alias(self.store.as_ref(), package_id, alias, target).await
    }

    pub async fn delete_alias(&self, package_id: Uuid, alias: &str) -> Result<bool, SendableError> {
        repository::packages::delete_alias(self.store.as_ref(), package_id, alias).await
    }

    pub async fn newest_version(&self, package_id: Uuid) -> Result<Option<i64>, SendableError> {
        Ok(
            repository::packages::fetch_package_versions(self.store.as_ref(), package_id)
                .await?
                .first()
                .map(|version| version.version),
        )
    }

    pub async fn export_package(
        &self,
        export_id: Uuid,
    ) -> Result<Option<CodePackage>, SendableError> {
        repository::packages::fetch_export_package(self.store.as_ref(), export_id).await
    }

    pub async fn resolve_invocation_target(
        &self,
        export_id: Uuid,
    ) -> Result<Option<PackageInvocationTarget>, SendableError> {
        repository::packages::resolve_invocation_target(self.store.as_ref(), export_id).await
    }

    pub async fn fetch_artifact(
        &self,
        digest: &str,
    ) -> Result<Option<PackageArtifact>, SendableError> {
        repository::packages::fetch_artifact(self.store.as_ref(), digest).await
    }

    pub async fn put_artifact_if_absent(
        &self,
        digest: &str,
        bytes: Vec<u8>,
    ) -> Result<PackageArtifact, SendableError> {
        repository::packages::put_artifact_if_absent(
            self.store.as_ref(),
            &self.blobs,
            digest,
            bytes,
        )
        .await
    }

    pub async fn open_artifact(
        &self,
        digest: &str,
    ) -> Result<repository::packages::ArtifactBytes, SendableError> {
        repository::packages::open_artifact(self.store.as_ref(), &self.blobs, digest, None).await
    }

    pub async fn packages_with_artifact(
        &self,
        digest: &str,
    ) -> Result<Vec<CodePackage>, SendableError> {
        repository::packages::packages_with_artifact(self.store.as_ref(), digest).await
    }
}

#[cfg(test)]
#[path = "code_packages_schema_tests.rs"]
mod schema_tests;
