//! packaged functions: published code, its versions, exports, aliases, and artifacts.
//!
//! one of the role traits `DatabaseImpl` composes. bound on this directly when a caller only
//! needs this slice of the store.
//!
//! the write surface is deliberately coarse. `publish_package_version` takes a whole package plus
//! its exports and does the upsert, the version-number assignment, and the export insert together,
//! because those three are one atomic release: a version whose exports landed separately would be
//! visible to the catalog in a state no publisher ever described.

use std::future::Future;

use uuid::Uuid;

use runinator_models::packages::CodePackage;
use runinator_models::packages::NewPackageVersion;
use runinator_models::packages::PackageAdapterWorkflow;
use runinator_models::packages::PackageAlias;
use runinator_models::packages::PackageArtifact;
use runinator_models::packages::PackageCatalogEntry;
use runinator_models::packages::PackageExport;
use runinator_models::packages::PackageVersion;
use runinator_platform::errors::SendableError;

/// Persistence for code packages.
pub trait PackageStore: Send + Sync + 'static {
    /// Upgrade stored runtime JSON before builtin installation performs typed package reads.
    ///
    /// This idempotent stopped-writer phase validates the canonical runtime and any declared
    /// manifest runtime/provider. It does not complete native binding or revision migration.
    /// After the final cutover marker is set, it performs no legacy-format remediation.
    fn prepare_package_cutover(&self) -> impl Future<Output = Result<(), SendableError>> + Send;

    /// Complete the stopped-writer upgrade from native providers and function packages.
    ///
    /// Called after builtin source packages are installed, before any worker or engine dispatch.
    /// Rewrites stored executable snapshots and pins existing native calls atomically. The durable
    /// marker makes subsequent startups a no-op; immutable artifact bytes are never changed.
    fn complete_package_cutover(
        &self,
        catalog: &[PackageCatalogEntry],
    ) -> impl Future<Output = Result<(), SendableError>> + Send;

    /// Record an artifact, or return the existing one when these bytes are already stored.
    ///
    /// Idempotent by digest: republishing identical bytes must not duplicate storage, which is the
    /// whole point of addressing an artifact by its content.
    fn upsert_package_artifact(
        &self,
        artifact: &PackageArtifact,
    ) -> impl Future<Output = Result<PackageArtifact, SendableError>> + Send;

    /// Fetch an artifact by digest.
    fn fetch_package_artifact(
        &self,
        digest: &str,
    ) -> impl Future<Output = Result<Option<PackageArtifact>, SendableError>> + Send;

    /// Delete an artifact. Fails while any version still references it; an artifact whose bytes
    /// disappeared out from under a pinned version would make that version unrunnable.
    fn delete_package_artifact(
        &self,
        digest: &str,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Publish one version: upsert the package, assign the next version number, insert the exports,
    /// and optionally move an alias — as one unit.
    fn publish_package_version(
        &self,
        request: &NewPackageVersion,
    ) -> impl Future<Output = Result<PackageVersion, SendableError>> + Send;

    /// Fetch every package, newest first.
    fn fetch_packages(
        &self,
    ) -> impl Future<Output = Result<Vec<CodePackage>, SendableError>> + Send;

    /// Fetch one package by its `(org, namespace, name)` identity.
    fn fetch_package(
        &self,
        org_id: Option<Uuid>,
        namespace: Option<&str>,
        name: &str,
    ) -> impl Future<Output = Result<Option<CodePackage>, SendableError>> + Send;

    /// Fetch one package by id.
    fn fetch_package_by_id(
        &self,
        package_id: Uuid,
    ) -> impl Future<Output = Result<Option<CodePackage>, SendableError>> + Send;

    /// Move a package's human-readable namespace/name alias without changing its UUID, versions,
    /// exports, or pinned consumers.
    fn move_package(
        &self,
        package_id: Uuid,
        namespace: Option<String>,
        name: String,
    ) -> impl Future<Output = Result<Option<CodePackage>, SendableError>> + Send;

    /// Archive a package. Versions, exports, adapters, and artifacts remain for pinned snapshots.
    fn delete_package(
        &self,
        package_id: Uuid,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Restore a previously archived package.
    fn restore_package(
        &self,
        package_id: Uuid,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Fetch a package's versions, newest first.
    fn fetch_package_versions(
        &self,
        package_id: Uuid,
    ) -> impl Future<Output = Result<Vec<PackageVersion>, SendableError>> + Send;

    /// Fetch one version by id.
    fn fetch_package_version(
        &self,
        version_id: Uuid,
    ) -> impl Future<Output = Result<Option<PackageVersion>, SendableError>> + Send;

    /// Fetch one version by its number within a package.
    fn fetch_package_version_by_number(
        &self,
        package_id: Uuid,
        version: i64,
    ) -> impl Future<Output = Result<Option<PackageVersion>, SendableError>> + Send;

    /// Fetch a version's exports.
    fn fetch_package_exports(
        &self,
        version_id: Uuid,
    ) -> impl Future<Output = Result<Vec<PackageExport>, SendableError>> + Send;

    /// Fetch one export by id.
    fn fetch_package_export(
        &self,
        export_id: Uuid,
    ) -> impl Future<Output = Result<Option<PackageExport>, SendableError>> + Send;

    /// Point an alias at a version, creating it if needed.
    fn set_package_alias(
        &self,
        package_id: Uuid,
        name: &str,
        version_id: Uuid,
    ) -> impl Future<Output = Result<PackageAlias, SendableError>> + Send;

    /// Fetch a package's aliases.
    fn fetch_package_aliases(
        &self,
        package_id: Uuid,
    ) -> impl Future<Output = Result<Vec<PackageAlias>, SendableError>> + Send;

    /// Resolve an alias to the version it names.
    fn fetch_package_alias(
        &self,
        package_id: Uuid,
        name: &str,
    ) -> impl Future<Output = Result<Option<PackageAlias>, SendableError>> + Send;

    /// Delete an alias. The version it pointed at is untouched.
    fn delete_package_alias(
        &self,
        package_id: Uuid,
        name: &str,
    ) -> impl Future<Output = Result<bool, SendableError>> + Send;

    /// Artifacts no version references any more.
    ///
    /// Deleting a package leaves its artifacts behind, because they are addressed by content and a
    /// *different* package may have published the same bytes. This is what a retention sweep reads
    /// to find the ones nothing points at.
    fn fetch_unreferenced_package_artifacts(
        &self,
    ) -> impl Future<Output = Result<Vec<PackageArtifact>, SendableError>> + Send;

    /// The flattened view of every published export: what the catalog is built from and what an
    /// offline compile is handed.
    ///
    /// Returns one entry per export of every version, with the aliases currently resolving to it.
    /// Callers that only want the current release filter by alias rather than asking for a
    /// different query, so a workflow pinned to an old version can still be type-checked.
    fn fetch_package_catalog(
        &self,
    ) -> impl Future<Output = Result<Vec<PackageCatalogEntry>, SendableError>> + Send;

    /// Record the adapter workflow generated for an export.
    fn upsert_package_adapter_workflow(
        &self,
        export_id: Uuid,
        workflow_id: Uuid,
    ) -> impl Future<Output = Result<PackageAdapterWorkflow, SendableError>> + Send;

    /// Fetch the adapter workflow for an export.
    fn fetch_package_adapter_workflow(
        &self,
        export_id: Uuid,
    ) -> impl Future<Output = Result<Option<PackageAdapterWorkflow>, SendableError>> + Send;
}
