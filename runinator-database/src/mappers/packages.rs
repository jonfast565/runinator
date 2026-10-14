//! row mappers for code packages.

use super::*;

fn decode<T: serde::de::DeserializeOwned>(raw: String) -> Result<T, SendableError> {
    serde_json::from_str(&raw).map_err(|error| crate::errors::PACKAGE_CORRUPT_STATE.error(error))
}

macro_rules! package_artifact_from_row {
    ($row:expr) => {{
        PackageArtifact {
            digest: $row.get("digest"),
            size_bytes: $row.get("size_bytes"),
            uri: $row.get("uri"),
            media_type: $row.get("media_type"),
            created_at: DateTime::<Utc>::from_timestamp($row.get("created_at"), 0)
                .unwrap_or_else(Utc::now),
        }
    }};
}

row_mapper!(row_to_package_artifact(row) -> PackageArtifact { package_artifact_from_row!(row) });

macro_rules! package_from_row {
    ($row:expr) => {{
        CodePackage {
            id: $row.get("id"),
            org_id: $row.get("org_id"),
            namespace: $row.get("namespace"),
            name: $row.get("name"),
            description: $row.get("description"),
            latest_version: $row.get("latest_version"),
            archived_at: $row
                .get::<Option<i64>, _>("archived_at")
                .and_then(|value| DateTime::<Utc>::from_timestamp(value, 0)),
            created_at: DateTime::<Utc>::from_timestamp($row.get("created_at"), 0)
                .unwrap_or_else(Utc::now),
            updated_at: DateTime::<Utc>::from_timestamp($row.get("updated_at"), 0)
                .unwrap_or_else(Utc::now),
        }
    }};
}

row_mapper!(row_to_code_package(row) -> CodePackage { package_from_row!(row) });

macro_rules! package_version_from_row {
    ($row:expr) => {{
        Ok(PackageVersion {
            id: $row.get("id"),
            package_id: $row.get("package_id"),
            version: $row.get("version"),
            artifact_digest: $row.get("artifact_digest"),
            manifest: decode($row.get::<String, _>("manifest"))?,
            runtime: decode($row.get::<String, _>("runtime"))?,
            published_by: $row.get("published_by"),
            created_at: DateTime::<Utc>::from_timestamp($row.get("created_at"), 0)
                .unwrap_or_else(Utc::now),
        })
    }};
}

fallible_row_mapper!(row_to_package_version(row) -> PackageVersion { package_version_from_row!(row) });

macro_rules! package_export_from_row {
    ($row:expr) => {{
        Ok(PackageExport {
            implementation: decode($row.get::<String, _>("implementation"))?,
            id: $row.get("id"),
            version_id: $row.get("version_id"),
            name: $row.get("name"),
            handler: $row.get("handler"),
            description: $row.get("description"),
            input: decode($row.get::<String, _>("input"))?,
            output: decode($row.get::<String, _>("output"))?,
            limits: decode($row.get::<String, _>("limits"))?,
        })
    }};
}

fallible_row_mapper!(row_to_package_export(row) -> PackageExport { package_export_from_row!(row) });

macro_rules! package_alias_from_row {
    ($row:expr) => {{
        PackageAlias {
            id: $row.get("id"),
            package_id: $row.get("package_id"),
            name: $row.get("name"),
            version_id: $row.get("version_id"),
            version: $row.get("version"),
            created_at: DateTime::<Utc>::from_timestamp($row.get("created_at"), 0)
                .unwrap_or_else(Utc::now),
            updated_at: DateTime::<Utc>::from_timestamp($row.get("updated_at"), 0)
                .unwrap_or_else(Utc::now),
        }
    }};
}

row_mapper!(row_to_package_alias(row) -> PackageAlias { package_alias_from_row!(row) });

macro_rules! package_adapter_workflow_from_row {
    ($row:expr) => {{
        PackageAdapterWorkflow {
            id: $row.get("id"),
            export_id: $row.get("export_id"),
            workflow_id: $row.get("workflow_id"),
            created_at: DateTime::<Utc>::from_timestamp($row.get("created_at"), 0)
                .unwrap_or_else(Utc::now),
        }
    }};
}

row_mapper!(row_to_package_adapter_workflow(row) -> PackageAdapterWorkflow {
    package_adapter_workflow_from_row!(row)
});

/// the flattened catalog view, joined across package, version, and export.
///
/// aliases are not in the join — a version may carry several — so they are filled in by the caller
/// from one extra query rather than by multiplying this result set.
macro_rules! package_catalog_entry_from_row {
    ($row:expr) => {{
        Ok(PackageCatalogEntry {
            implementation: decode($row.get::<String, _>("implementation"))?,
            package_id: $row.get("package_id"),
            package_name: $row.get("package_name"),
            namespace: $row.get("namespace"),
            version_id: $row.get("version_id"),
            version: $row.get("version"),
            export_id: $row.get("export_id"),
            export_name: $row.get("export_name"),
            artifact_digest: $row.get("artifact_digest"),
            description: $row.get("description"),
            input: decode($row.get::<String, _>("input"))?,
            output: decode($row.get::<String, _>("output"))?,
            aliases: Vec::new(),
            provider: runinator_models::packages::provider_metadata(&decode::<
                runinator_models::value::Value,
            >(
                $row.get::<String, _>("manifest"),
            )?)
            .map_err(|error| crate::errors::PACKAGE_CORRUPT_STATE.error(error))?,
        })
    }};
}

fallible_row_mapper!(row_to_package_catalog_entry(row) -> PackageCatalogEntry {
    package_catalog_entry_from_row!(row)
});
