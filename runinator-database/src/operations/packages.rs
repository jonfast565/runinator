//! packaged functions: published code, its versions, exports, aliases, and artifacts.
//!
//! the `PackageStore` half of the generic sql implementation. bodies are written once, over any
//! `SqlBackend`; see `super` for the shared helpers they call.

use super::*;

/// every column `mappers::row_to_code_package` reads.
const CODE_PACKAGE_COLUMNS: &str =
    "id, org_id, namespace, name, description, latest_version, archived_at, created_at, updated_at";
const PACKAGE_VERSION_COLUMNS: &str =
    "id, package_id, version, artifact_digest, manifest, runtime, published_by, created_at";
const PACKAGE_EXPORT_COLUMNS: &str =
    "id, version_id, name, handler, description, input, output, limits, implementation";
const PACKAGE_ALIAS_COLUMNS: &str =
    "a.id, a.package_id, a.name, a.version_id, v.version, a.created_at, a.updated_at";
const PACKAGE_ARTIFACT_COLUMNS: &str = "digest, size_bytes, uri, media_type, created_at";
const PACKAGE_ADAPTER_COLUMNS: &str = "id, export_id, workflow_id, created_at";

/// render a package's `(org, namespace, name)` identity into the single column its uniqueness lives
/// on.
///
/// the triple has two nullable halves and every supported engine treats NULLs as distinct in a
/// unique index, so uniqueness has to be carried by a value that is never null. the separator is a
/// character no namespace or name may contain, which is what keeps `a` + `b.c` from colliding with
/// `a.b` + `c`.
fn identity_key(org_id: Option<Uuid>, namespace: Option<&str>, name: &str) -> String {
    let org = org_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "global".to_string());
    format!("{org}\u{1f}{}\u{1f}{name}", namespace.unwrap_or(""))
}

// the bound list is repeated verbatim in every role impl in this directory. it stays spelled out
// rather than hidden behind a macro so that type errors inside the query bodies — the part that
// actually gets edited — keep pointing at real source lines instead of a macro expansion.
impl<B> PackageStore for SqlStore<B>
where
    B: SqlBackend,
    // encode bounds for every bound value type.
    for<'q> i64: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> bool: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> &'q str: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> String: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Vec<u8>: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Uuid: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Option<i64>: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Option<String>: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Option<Uuid>: Encode<'q, B::Db> + Type<B::Db>,
    // decode bounds (operations read a couple of columns directly; mappers read the rest).
    for<'r> i64: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> String: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> bool: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> Uuid: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> Option<i64>: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> Option<String>: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> Option<Uuid>: Decode<'r, B::Db> + Type<B::Db>,
    for<'r> Vec<u8>: Decode<'r, B::Db> + Type<B::Db>,
    // row indexing + executor plumbing.
    usize: ColumnIndex<<B::Db as Database>::Row>,
    for<'c> &'c str: ColumnIndex<<B::Db as Database>::Row>,
    <B::Db as Database>::Arguments: IntoArguments<B::Db>,
    for<'c> &'c mut <B::Db as Database>::Connection: Executor<'c, Database = B::Db>,
    <B::Db as Database>::QueryResult: RowsAffected,
{
    async fn prepare_package_cutover(&self) -> Result<(), SendableError> {
        use super::package_cutover::PackageCutover;
        use crate::errors::PACKAGE_CORRUPT_STATE;
        use runinator_models::packages::PackageRuntimeSpec;
        let mut tx = self.pool().begin().await?;
        sqlx::query("UPDATE package_cutover_state SET completed = completed WHERE id = 1")
            .execute(&mut *tx)
            .await?;
        let completed: i64 =
            sqlx::query_scalar("SELECT completed FROM package_cutover_state WHERE id = 1")
                .fetch_one(&mut *tx)
                .await?;
        if completed == 1 {
            tx.commit().await?;
            return Ok(());
        }
        let rows = sqlx::query("SELECT id, runtime, manifest FROM package_versions ORDER BY id")
            .fetch_all(&mut *tx)
            .await?;
        for row in rows {
            let id = row.get::<Uuid, _>("id");
            let corrupt = |field: &str, error: String| {
                PACKAGE_CORRUPT_STATE.error(format!("version {id} {field}: {error}"))
            };
            let mut runtime: serde_json::Value =
                serde_json::from_str(&row.get::<String, _>("runtime"))
                    .map_err(|error| corrupt("runtime", error.to_string()))?;
            let mut manifest: serde_json::Value =
                serde_json::from_str(&row.get::<String, _>("manifest"))
                    .map_err(|error| corrupt("manifest", error.to_string()))?;
            let original_runtime = runtime.clone();
            let original_manifest = manifest.clone();
            PackageCutover::rewrite_runtime(&mut runtime)?;
            let canonical: PackageRuntimeSpec = serde_json::from_value(runtime.clone())
                .map_err(|error| corrupt("runtime", error.to_string()))?;
            canonical
                .validate()
                .map_err(|error| corrupt("runtime", error.to_string()))?;
            if let Some(declared) = manifest.get_mut("runtime") {
                PackageCutover::rewrite_runtime(declared)?;
                let declared: PackageRuntimeSpec = serde_json::from_value(declared.clone())
                    .map_err(|error| corrupt("manifest.runtime", error.to_string()))?;
                declared
                    .validate()
                    .map_err(|error| corrupt("manifest.runtime", error.to_string()))?;
                if canonical != declared {
                    return Err(corrupt(
                        "manifest.runtime",
                        "does not match the stored runtime".into(),
                    ));
                }
            }
            let manifest_value: runinator_models::value::Value =
                serde_json::from_value(manifest.clone())
                    .map_err(|error| corrupt("manifest", error.to_string()))?;
            runinator_models::packages::provider_metadata(&manifest_value)
                .map_err(|error| corrupt("manifest.provider", error.to_string()))?;
            if runtime == original_runtime && manifest == original_manifest {
                continue;
            }
            sqlx::query(
                &self.render("UPDATE package_versions SET runtime = ?, manifest = ? WHERE id = ?"),
            )
            .bind(runtime.to_string())
            .bind(manifest.to_string())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn complete_package_cutover(
        &self,
        catalog: &[PackageCatalogEntry],
    ) -> Result<(), SendableError> {
        use super::cutover_workflow_revision::CutoverWorkflowRevision;
        use super::package_cutover::{PackageCutover, invalid};
        self.prepare_package_cutover().await?;
        let mut tx = self.pool().begin().await?;
        // Lock the marker before reading it: concurrent startup replicas must not rewrite the
        // same records or compute revision digests from different intermediate snapshots.
        sqlx::query("UPDATE package_cutover_state SET completed = completed WHERE id = 1")
            .execute(&mut *tx)
            .await?;
        let completed: i64 =
            sqlx::query_scalar("SELECT completed FROM package_cutover_state WHERE id = 1")
                .fetch_one(&mut *tx)
                .await?;
        if completed == 1 {
            tx.commit().await?;
            return Ok(());
        }

        let mut cutover = PackageCutover::new(catalog);
        for row in sqlx::query("SELECT id, input FROM package_exports")
            .fetch_all(&mut *tx)
            .await?
        {
            let parameters: Vec<runinator_models::providers::ParameterMetadata> =
                serde_json::from_str(&row.get::<String, _>("input")).map_err(|error| {
                    invalid(format!("invalid stored package input schema: {error}"))
                })?;
            cutover.export_inputs.insert(
                row.get::<Uuid, _>("id"),
                parameters
                    .into_iter()
                    .map(|parameter| parameter.name)
                    .collect(),
            );
        }
        let rows = sqlx::query("SELECT id, digest, version, definition, input_schema, output_schema FROM workflow_revisions")
            .fetch_all(&mut *tx).await?;
        let mut pending = Vec::with_capacity(rows.len());
        for row in rows {
            let mut definition: serde_json::Value =
                serde_json::from_str(&row.get::<String, _>("definition"))?;
            let original = definition.clone();
            cutover.rewrite(&mut definition)?;
            let changed = original != definition;
            pending.push(CutoverWorkflowRevision {
                id: row.get("id"),
                old_digest: row.get("digest"),
                definition,
                version: row.get::<String, _>("version").parse()?,
                input_type: serde_json::from_str(&row.get::<String, _>("input_schema"))?,
                output_type: row
                    .get::<Option<String>, _>("output_schema")
                    .map(|raw| serde_json::from_str(&raw))
                    .transpose()?
                    .unwrap_or_default(),
                changed,
            });
        }
        // A revision can pin a child revision. Upgrade dependencies first so each parent digest
        // covers its final child pin. A cyclic digest dependency cannot be represented faithfully.
        while !pending.is_empty() {
            let pending_digests: std::collections::BTreeSet<_> = pending
                .iter()
                .map(|revision| revision.old_digest.clone())
                .collect();
            let before = pending.len();
            let mut index = 0;
            while index < pending.len() {
                let mut dependencies = Vec::new();
                PackageCutover::dependencies(&pending[index].definition, &mut dependencies);
                if dependencies.iter().any(|digest| {
                    pending_digests.contains(digest) && !cutover.digests.contains_key(digest)
                }) {
                    index += 1;
                    continue;
                }
                let mut revision = pending.remove(index);
                let before = revision.definition.clone();
                cutover.rewrite(&mut revision.definition)?;
                let digest = if revision.changed
                    || before != revision.definition
                    || revision.old_digest.is_empty()
                {
                    revision.digest()?
                } else {
                    revision.old_digest.clone()
                };
                if !revision.old_digest.is_empty()
                    && cutover
                        .digests
                        .insert(revision.old_digest.clone(), digest.clone())
                        .is_some_and(|previous| previous != digest)
                {
                    return Err(invalid(
                        "stored workflow revisions share a digest but have different upgraded contracts",
                    ));
                }
                sqlx::query(&self.render(
                    "UPDATE workflow_revisions SET definition = ?, digest = ? WHERE id = ?",
                ))
                .bind(revision.definition.to_string())
                .bind(digest)
                .bind(revision.id)
                .execute(&mut *tx)
                .await?;
            }
            if before == pending.len() {
                return Err(invalid(
                    "package upgrade found a cyclic workflow revision digest dependency",
                ));
            }
        }

        // Explicitly selected executable fields only. Never rename arbitrary workflow inputs,
        // output values, files, credential data, or user metadata that happen to use old words.
        for (table, primary_key, column) in [
            ("workflows", "id", "definition"),
            ("workflow_runs", "id", "workflow_snapshot"),
            ("workflow_runs", "id", "extra_json"),
            ("workflow_vm_modules", "workflow_run_id", "module_json"),
            ("workflow_continuations", "id", "continuation_json"),
            ("workflow_effects", "id", "request_json"),
            ("workflow_effect_dispatches", "id", "command_json"),
            ("workflow_journal_entries", "id", "entry_json"),
            ("notification_deliveries", "id", "command_json"),
            ("broker_messages", "id", "payload"),
            ("dead_letters", "id", "payload"),
            ("catalog_items", "id", "document"),
        ] {
            let select = if table == "workflow_vm_modules" {
                "SELECT m.workflow_run_id AS record_id, m.module_json AS document, r.workflow_snapshot AS snapshot FROM workflow_vm_modules m JOIN workflow_runs r ON r.id = m.workflow_run_id WHERE m.module_json IS NOT NULL".to_string()
            } else {
                format!(
                    "SELECT {primary_key} AS record_id, {column} AS document FROM {table} WHERE {column} IS NOT NULL"
                )
            };
            let rows = sqlx::query(&self.render(&select))
                .fetch_all(&mut *tx)
                .await?;
            for row in rows {
                let original = row.get::<String, _>("document");
                let mut document: serde_json::Value =
                    serde_json::from_str(&original).map_err(|error| {
                        invalid(format!("invalid stored JSON in {table}.{column}: {error}"))
                    })?;
                let before = document.clone();
                cutover.rewrite(&mut document)?;
                if table == "workflow_vm_modules" {
                    let module = document
                        .as_object_mut()
                        .ok_or_else(|| invalid("stored workflow module must be an object"))?;
                    if !module.contains_key("workspace_affinity")
                        && let Some(snapshot) = row.get::<Option<String>, _>("snapshot")
                    {
                        let snapshot: serde_json::Value =
                            serde_json::from_str(&snapshot).map_err(|error| {
                                invalid(format!(
                                    "invalid stored workflow snapshot for module: {error}"
                                ))
                            })?;
                        if let Some(workspace) = snapshot.pointer("/definition/metadata/workspace")
                        {
                            module.insert(
                                "workspace_affinity".into(),
                                serde_json::json!({
                                    "$workspace_default": workspace
                                }),
                            );
                        }
                    }
                }
                if document == before {
                    continue;
                }
                sqlx::query(&self.render(&format!(
                    "UPDATE {table} SET {column} = ? WHERE {primary_key} = ?"
                )))
                .bind(document.to_string())
                .bind(row.get::<Uuid, _>("record_id"))
                .execute(&mut *tx)
                .await?;
            }
        }

        let cipher = runinator_secrets::secret_cipher::SecretCipher::process_default();
        let rows = sqlx::query(
            "SELECT id, value FROM settings WHERE kind = 'config' AND scope = 'foreign_languages'",
        )
        .fetch_all(&mut *tx)
        .await?;
        for row in rows {
            let id = row.get::<Uuid, _>("id");
            let bytes = row.get::<Vec<u8>, _>("value");
            let plaintext = cipher.try_decrypt(&bytes).ok_or_else(|| invalid(format!("cannot decrypt foreign-language runtime configuration {id} during package upgrade")))?;
            let mut document: serde_json::Value =
                serde_json::from_slice(&plaintext).map_err(|error| {
                    invalid(format!(
                        "invalid foreign-language runtime configuration {id}: {error}"
                    ))
                })?;
            let before = document.clone();
            PackageCutover::rewrite_runtime_setting(&mut document)?;
            if before == document {
                continue;
            }
            let bytes = cipher.encrypt(&serde_json::to_vec(&document)?);
            sqlx::query(&self.render("UPDATE settings SET value = ? WHERE id = ?"))
                .bind(bytes)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM catalog_items WHERE uri = 'runinator://providers/functions' OR uri LIKE 'runinator://providers/functions.%'").execute(&mut *tx).await?;
        sqlx::query(&self.render(
            "UPDATE package_cutover_state SET completed = 1, completed_at = ? WHERE id = 1",
        ))
        .bind(Utc::now().timestamp())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn upsert_package_artifact(
        &self,
        artifact: &PackageArtifact,
    ) -> Result<PackageArtifact, SendableError> {
        // keyed by content, so a repeat publish of identical bytes keeps the original row (and its
        // created_at) rather than rewriting it.
        let conflict = self.dialect().on_conflict_nothing("digest", "digest");
        sqlx::query(&self.render(&format!(
            "INSERT INTO package_artifacts ({PACKAGE_ARTIFACT_COLUMNS}) VALUES (?, ?, ?, ?, ?) {conflict}"
        )))
        .bind(artifact.digest.as_str())
        .bind(artifact.size_bytes)
        .bind(artifact.uri.as_str())
        .bind(artifact.media_type.as_str())
        .bind(artifact.created_at.timestamp())
        .execute(self.pool())
        .await?;
        self.fetch_package_artifact(&artifact.digest)
            .await?
            .ok_or_else(|| crate::errors::FUNCTION_ARTIFACT_MISSING.error(artifact.digest.clone()))
    }

    async fn fetch_package_artifact(
        &self,
        digest: &str,
    ) -> Result<Option<PackageArtifact>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_ARTIFACT_COLUMNS} FROM package_artifacts WHERE digest = ?"
        )))
        .bind(digest)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(|row| mappers::row_to_package_artifact(&row)))
    }

    async fn delete_package_artifact(&self, digest: &str) -> Result<bool, SendableError> {
        // a version pinned to these bytes must stay runnable, so the reference check is here rather
        // than left to a foreign key error the caller would have to interpret.
        let referenced: i64 = sqlx::query_scalar(
            &self.render("SELECT COUNT(*) FROM package_versions WHERE artifact_digest = ?"),
        )
        .bind(digest)
        .fetch_one(self.pool())
        .await?;
        if referenced > 0 {
            return Err(crate::errors::FUNCTION_ARTIFACT_IN_USE
                .error(format!("{digest} is referenced by {referenced} version(s)")));
        }
        let result = sqlx::query(&self.render("DELETE FROM package_artifacts WHERE digest = ?"))
            .bind(digest)
            .execute(self.pool())
            .await?;
        Ok(result.affected() > 0)
    }

    async fn fetch_unreferenced_package_artifacts(
        &self,
    ) -> Result<Vec<PackageArtifact>, SendableError> {
        // a left join rather than `NOT IN`: the three engines disagree about how `NOT IN` treats a
        // null in the subquery, and a null `artifact_digest` would make the whole set empty on one
        // of them — which would silently disable the sweep rather than fail it.
        let rows = sqlx::query(&self.render(
            "SELECT a.digest, a.size_bytes, a.uri, a.media_type, a.created_at \
             FROM package_artifacts a \
             LEFT JOIN package_versions v ON v.artifact_digest = a.digest \
             WHERE v.id IS NULL ORDER BY a.created_at ASC",
        ))
        .fetch_all(self.pool())
        .await?;
        let _ = PACKAGE_ARTIFACT_COLUMNS;
        Ok(rows.iter().map(mappers::row_to_package_artifact).collect())
    }

    async fn publish_package_version(
        &self,
        request: &NewPackageVersion,
    ) -> Result<PackageVersion, SendableError> {
        let now = Utc::now().timestamp();
        let identity = identity_key(
            request.package.org_id,
            request.package.namespace.as_deref(),
            &request.package.name,
        );
        let mut tx = self.pool().begin().await?;

        // upsert the package. the identity key carries the uniqueness, so a concurrent publish of
        // the same package converges on one row instead of racing to create two.
        let package_conflict = self
            .dialect()
            .on_conflict_update("identity_key", &["description", "updated_at"]);
        let package_id = Uuid::now_v7();
        sqlx::query(&self.render(&format!(
            "INSERT INTO code_packages (id, org_id, namespace, name, identity_key, description, latest_version, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, NULL, ?, ?) {package_conflict}"
        )))
        .bind(package_id)
        .bind(request.package.org_id)
        .bind(request.package.namespace.clone())
        .bind(request.package.name.as_str())
        .bind(identity.as_str())
        .bind(request.package.description.clone())
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        let package_id: Uuid =
            sqlx::query_scalar(&self.render("SELECT id FROM code_packages WHERE identity_key = ?"))
                .bind(identity.as_str())
                .fetch_one(&mut *tx)
                .await?;

        // the version number is assigned here rather than by the publisher: it is what a binding
        // names, so two publishers must never both decide they are version 3.
        let next_version: i64 = sqlx::query_scalar(&self.render(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM package_versions WHERE package_id = ?",
        ))
        .bind(package_id)
        .fetch_one(&mut *tx)
        .await?;

        let version_id = Uuid::now_v7();
        let runtime = serde_json::to_string(&request.runtime)?;
        sqlx::query(&self.render(&format!(
            "INSERT INTO package_versions ({PACKAGE_VERSION_COLUMNS}) VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
        )))
        .bind(version_id)
        .bind(package_id)
        .bind(next_version)
        .bind(request.artifact_digest.as_str())
        .bind(request.manifest.to_string())
        .bind(runtime)
        .bind(Option::<Uuid>::None)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        for export in &request.exports {
            sqlx::query(&self.render(&format!(
                "INSERT INTO package_exports ({PACKAGE_EXPORT_COLUMNS}, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
            )))
            .bind(Uuid::now_v7())
            .bind(version_id)
            .bind(export.name.as_str())
            .bind(export.handler.as_str())
            .bind(export.description.clone())
            .bind(serde_json::to_string(&export.input)?)
            .bind(serde_json::to_string(&export.output)?)
            .bind(serde_json::to_string(&export.limits)?)
            .bind(serde_json::to_string(&export.implementation)?)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }

        if let Some(alias) = &request.alias {
            let alias_conflict = self
                .dialect()
                .on_conflict_update("package_id, name", &["version_id", "updated_at"]);
            sqlx::query(&self.render(&format!(
                "INSERT INTO package_aliases (id, package_id, name, version_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?) {alias_conflict}"
            )))
            .bind(Uuid::now_v7())
            .bind(package_id)
            .bind(alias.as_str())
            .bind(version_id)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }

        // `latest_version` is denormalised onto the package so a listing does not join; it tracks
        // the newest published version, not whatever an alias happens to point at.
        sqlx::query(
            &self
                .render("UPDATE code_packages SET latest_version = ?, updated_at = ? WHERE id = ?"),
        )
        .bind(next_version)
        .bind(now)
        .bind(package_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        self.fetch_package_version(version_id)
            .await?
            .ok_or_else(|| crate::errors::FUNCTION_VERSION_MISSING.error(version_id))
    }

    async fn fetch_packages(&self) -> Result<Vec<CodePackage>, SendableError> {
        let rows = sqlx::query(&self.render(&format!(
            "SELECT {CODE_PACKAGE_COLUMNS} FROM code_packages ORDER BY created_at DESC"
        )))
        .fetch_all(self.pool())
        .await?;
        Ok(rows.iter().map(mappers::row_to_code_package).collect())
    }

    async fn fetch_package(
        &self,
        org_id: Option<Uuid>,
        namespace: Option<&str>,
        name: &str,
    ) -> Result<Option<CodePackage>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {CODE_PACKAGE_COLUMNS} FROM code_packages WHERE identity_key = ?"
        )))
        .bind(identity_key(org_id, namespace, name))
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(|row| mappers::row_to_code_package(&row)))
    }

    async fn fetch_package_by_id(
        &self,
        package_id: Uuid,
    ) -> Result<Option<CodePackage>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {CODE_PACKAGE_COLUMNS} FROM code_packages WHERE id = ?"
        )))
        .bind(package_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(|row| mappers::row_to_code_package(&row)))
    }

    async fn move_package(
        &self,
        package_id: Uuid,
        namespace: Option<String>,
        name: String,
    ) -> Result<Option<CodePackage>, SendableError> {
        let Some(package) = self.fetch_package_by_id(package_id).await? else {
            return Ok(None);
        };
        let identity = identity_key(package.org_id, namespace.as_deref(), &name);
        sqlx::query(&self.render(
            "UPDATE code_packages SET namespace = ?, name = ?, identity_key = ?, updated_at = ? WHERE id = ?",
        ))
        .bind(namespace)
        .bind(name)
        .bind(identity)
        .bind(Utc::now().timestamp())
        .bind(package_id)
        .execute(self.pool())
        .await?;
        self.fetch_package_by_id(package_id).await
    }

    async fn delete_package(&self, package_id: Uuid) -> Result<bool, SendableError> {
        let now = Utc::now().timestamp();
        let result = sqlx::query(&self.render(
            "UPDATE code_packages SET archived_at = ?, updated_at = ? \
             WHERE id = ? AND archived_at IS NULL",
        ))
        .bind(now)
        .bind(now)
        .bind(package_id)
        .execute(self.pool())
        .await?;
        Ok(result.affected() > 0)
    }

    async fn restore_package(&self, package_id: Uuid) -> Result<bool, SendableError> {
        let now = Utc::now().timestamp();
        let result = sqlx::query(&self.render(
            "UPDATE code_packages SET archived_at = NULL, updated_at = ? \
             WHERE id = ? AND archived_at IS NOT NULL",
        ))
        .bind(now)
        .bind(package_id)
        .execute(self.pool())
        .await?;
        Ok(result.affected() > 0)
    }

    async fn fetch_package_versions(
        &self,
        package_id: Uuid,
    ) -> Result<Vec<PackageVersion>, SendableError> {
        let rows = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_VERSION_COLUMNS} FROM package_versions WHERE package_id = ? ORDER BY version DESC"
        )))
        .bind(package_id)
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(mappers::row_to_package_version).collect()
    }

    async fn fetch_package_version(
        &self,
        version_id: Uuid,
    ) -> Result<Option<PackageVersion>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_VERSION_COLUMNS} FROM package_versions WHERE id = ?"
        )))
        .bind(version_id)
        .fetch_optional(self.pool())
        .await?;
        row.map(|row| mappers::row_to_package_version(&row))
            .transpose()
    }

    async fn fetch_package_version_by_number(
        &self,
        package_id: Uuid,
        version: i64,
    ) -> Result<Option<PackageVersion>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_VERSION_COLUMNS} FROM package_versions WHERE package_id = ? AND version = ?"
        )))
        .bind(package_id)
        .bind(version)
        .fetch_optional(self.pool())
        .await?;
        row.map(|row| mappers::row_to_package_version(&row))
            .transpose()
    }

    async fn fetch_package_exports(
        &self,
        version_id: Uuid,
    ) -> Result<Vec<PackageExport>, SendableError> {
        let rows = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_EXPORT_COLUMNS} FROM package_exports WHERE version_id = ? ORDER BY name"
        )))
        .bind(version_id)
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(mappers::row_to_package_export).collect()
    }

    async fn fetch_package_export(
        &self,
        export_id: Uuid,
    ) -> Result<Option<PackageExport>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_EXPORT_COLUMNS} FROM package_exports WHERE id = ?"
        )))
        .bind(export_id)
        .fetch_optional(self.pool())
        .await?;
        row.map(|row| mappers::row_to_package_export(&row))
            .transpose()
    }

    async fn set_package_alias(
        &self,
        package_id: Uuid,
        name: &str,
        version_id: Uuid,
    ) -> Result<PackageAlias, SendableError> {
        // the alias records the version *number* too, so a listing can show `production -> 3`
        // without a join; read it from the version rather than trusting a caller-supplied one.
        let _: i64 = sqlx::query_scalar(
            &self.render("SELECT version FROM package_versions WHERE id = ? AND package_id = ?"),
        )
        .bind(version_id)
        .bind(package_id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| {
            crate::errors::FUNCTION_VERSION_MISSING.error(format!(
                "{version_id} is not a version of package {package_id}"
            ))
        })?;

        let now = Utc::now().timestamp();
        let conflict = self
            .dialect()
            .on_conflict_update("package_id, name", &["version_id", "updated_at"]);
        sqlx::query(&self.render(&format!(
            "INSERT INTO package_aliases (id, package_id, name, version_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?) {conflict}"
        )))
        .bind(Uuid::now_v7())
        .bind(package_id)
        .bind(name)
        .bind(version_id)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;

        self.fetch_package_alias(package_id, name)
            .await?
            .ok_or_else(|| crate::errors::FUNCTION_ALIAS_MISSING.error(name.to_string()))
    }

    async fn fetch_package_aliases(
        &self,
        package_id: Uuid,
    ) -> Result<Vec<PackageAlias>, SendableError> {
        let rows = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_ALIAS_COLUMNS} FROM package_aliases a INNER JOIN package_versions v ON v.id = a.version_id WHERE a.package_id = ? ORDER BY a.name"
        )))
        .bind(package_id)
        .fetch_all(self.pool())
        .await?;
        Ok(rows.iter().map(mappers::row_to_package_alias).collect())
    }

    async fn fetch_package_alias(
        &self,
        package_id: Uuid,
        name: &str,
    ) -> Result<Option<PackageAlias>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_ALIAS_COLUMNS} FROM package_aliases a INNER JOIN package_versions v ON v.id = a.version_id WHERE a.package_id = ? AND a.name = ?"
        )))
        .bind(package_id)
        .bind(name)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(|row| mappers::row_to_package_alias(&row)))
    }

    async fn delete_package_alias(
        &self,
        package_id: Uuid,
        name: &str,
    ) -> Result<bool, SendableError> {
        let result = retry_delete(|| async {
            sqlx::query(
                &self.render("DELETE FROM package_aliases WHERE package_id = ? AND name = ?"),
            )
            .bind(package_id)
            .bind(name)
            .execute(self.pool())
            .await
        })
        .await?;
        Ok(result.affected() > 0)
    }

    async fn fetch_package_catalog(&self) -> Result<Vec<PackageCatalogEntry>, SendableError> {
        let rows = sqlx::query(&self.render(
            "SELECT p.id AS package_id, p.name AS package_name, p.namespace AS namespace, \
                    v.id AS version_id, v.version AS version, v.artifact_digest AS artifact_digest, \
                    e.id AS export_id, e.name AS export_name, e.description AS description, \
                    e.input AS input, e.output AS output, e.implementation AS implementation, v.manifest AS manifest \
             FROM package_exports e \
             JOIN package_versions v ON v.id = e.version_id \
             JOIN code_packages p ON p.id = v.package_id \
             WHERE p.archived_at IS NULL \
             ORDER BY p.name, v.version DESC, e.name",
        ))
        .fetch_all(self.pool())
        .await?;
        let mut entries: Vec<PackageCatalogEntry> = rows
            .iter()
            .map(mappers::row_to_package_catalog_entry)
            .collect::<Result<_, _>>()?;

        // aliases are attached in a second pass rather than joined: a version may carry several, and
        // joining them would multiply every export row by its version's alias count.
        let alias_rows =
            sqlx::query(&self.render("SELECT version_id, name FROM package_aliases ORDER BY name"))
                .fetch_all(self.pool())
                .await?;
        let mut aliases: HashMap<Uuid, Vec<String>> = HashMap::new();
        for row in &alias_rows {
            aliases
                .entry(row.get("version_id"))
                .or_default()
                .push(row.get("name"));
        }
        for entry in &mut entries {
            if let Some(names) = aliases.get(&entry.version_id) {
                entry.aliases = names.clone();
            }
        }
        Ok(entries)
    }

    async fn upsert_package_adapter_workflow(
        &self,
        export_id: Uuid,
        workflow_id: Uuid,
    ) -> Result<PackageAdapterWorkflow, SendableError> {
        let now = Utc::now().timestamp();
        let conflict = self
            .dialect()
            .on_conflict_update("export_id", &["workflow_id"]);
        sqlx::query(&self.render(&format!(
            "INSERT INTO package_adapter_workflows ({PACKAGE_ADAPTER_COLUMNS}) VALUES (?, ?, ?, ?) {conflict}"
        )))
        .bind(Uuid::now_v7())
        .bind(export_id)
        .bind(workflow_id)
        .bind(now)
        .execute(self.pool())
        .await?;
        self.fetch_package_adapter_workflow(export_id)
            .await?
            .ok_or_else(|| crate::errors::FUNCTION_ADAPTER_MISSING.error(export_id))
    }

    async fn fetch_package_adapter_workflow(
        &self,
        export_id: Uuid,
    ) -> Result<Option<PackageAdapterWorkflow>, SendableError> {
        let row = sqlx::query(&self.render(&format!(
            "SELECT {PACKAGE_ADAPTER_COLUMNS} FROM package_adapter_workflows WHERE export_id = ?"
        )))
        .bind(export_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(|row| mappers::row_to_package_adapter_workflow(&row)))
    }
}

#[cfg(test)]
#[path = "functions_tests.rs"]
mod tests;
