//! function packages: the client-side half of publishing packaged code.
//!
//! a package is a directory holding a [`manifest::MANIFEST_FILE`] plus whatever code it ships. this
//! module reads the manifest, archives the directory deterministically, and produces the publish
//! request the web service records. as with workflow packs, everything here runs on the client —
//! the backend only ever sees an archive it can address by digest and a request describing it.

mod archive;
mod glob;
mod manifest;

pub use archive::{DEFAULT_EXCLUDES, PackageArchive, archive_contents, archive_directory};
pub use manifest::{MANIFEST_FILE, PackageManifest};

use std::path::Path;

use runinator_models::packages::{
    NewPackageVersion, PROVISIONAL_PACKAGE_VERSION, PackageCatalogEntry,
};
use uuid::Uuid;

use crate::errors::Result;

/// a package directory read and archived: everything a publish needs.
#[derive(Debug, Clone)]
pub struct PackageSource {
    pub manifest: PackageManifest,
    pub archive: PackageArchive,
}

impl PackageSource {
    /// Archive a regenerated manifest without modifying the author's working directory.
    pub fn with_manifest(directory: &Path, manifest: PackageManifest) -> Result<Self> {
        manifest.validate()?;
        let bytes = serde_json::to_vec(&manifest)?;
        let mut extra = runinator_package_sdk::runtime_files(&manifest.runtime)
            .map_err(crate::errors::PackError::source)?
            .to_vec();
        extra.push((MANIFEST_FILE, bytes.as_slice()));
        let archive = archive::archive_directory_with_files(directory, &manifest.exclude, &extra)?;
        Ok(Self { manifest, archive })
    }
    /// read, validate, and archive a package directory.
    pub fn load(directory: &Path) -> Result<Self> {
        let manifest = PackageManifest::load(directory)?;
        let extra = runinator_package_sdk::runtime_files(&manifest.runtime)
            .map_err(crate::errors::PackError::source)?;
        let archive = archive::archive_directory_with_files(directory, &manifest.exclude, extra)?;
        Ok(Self { manifest, archive })
    }

    /// the publish request for this source's archive.
    pub fn publish_request(&self) -> NewPackageVersion {
        self.manifest.publish_request(&self.archive.digest)
    }

    /// the fully qualified package name, `namespace.name` or just `name`.
    pub fn qualified_name(&self) -> String {
        match &self.manifest.namespace {
            Some(namespace) => format!("{namespace}.{}", self.manifest.name),
            None => self.manifest.name.clone(),
        }
    }

    /// Catalog entries used while compiling a workflow pack that also publishes this source.
    ///
    /// The database decides real package, version, and export UUIDs, so these values are only
    /// stable temporary references. The pack import service recognises the
    /// reserved version number and resolves them against the versions it just published before the
    /// workflow is stored. IDs are nevertheless deterministic: a re-apply compiles identical
    /// source to identical bytes and diagnostics remain stable across machines.
    pub fn provisional_catalog_entries(&self) -> Vec<PackageCatalogEntry> {
        let qualified_name = self.qualified_name();
        let package_id = provisional_id("package", &qualified_name, &self.archive.digest);
        let version_id = provisional_id("version", &qualified_name, &self.archive.digest);
        self.manifest
            .sorted_exports()
            .into_iter()
            .map(|export| PackageCatalogEntry {
                implementation: export.implementation,
                package_id,
                package_name: self.manifest.name.clone(),
                namespace: self.manifest.namespace.clone(),
                version_id,
                version: PROVISIONAL_PACKAGE_VERSION,
                export_id: provisional_id(
                    "export",
                    &format!("{qualified_name}.{}", export.name),
                    &self.archive.digest,
                ),
                export_name: export.name,
                artifact_digest: self.archive.digest.clone(),
                description: export.description,
                input: export.input,
                output: export.output,
                aliases: self.manifest.alias.clone().into_iter().collect(),
                provider: self.manifest.provider.clone(),
            })
            .collect()
    }
}

fn provisional_id(kind: &str, name: &str, digest: &str) -> Uuid {
    Uuid::new_v5(
        &Uuid::NAMESPACE_URL,
        format!("runinator.pack.provisional.{kind}:{name}:{digest}").as_bytes(),
    )
}

/// true when a directory looks like a function package.
pub fn is_package_source(path: &Path) -> bool {
    path.is_dir() && path.join(MANIFEST_FILE).is_file()
}

/// find the function packages a pack carries.
///
/// a pack directory may hold function packages beside its `.rexrap` files — each is a subdirectory with
/// its own manifest. searched one level deep only: a package's *own* subdirectories are its code,
/// and recursing into them would treat a vendored dependency that happened to carry a manifest as a
/// second package to publish.
pub fn discover_package_sources(pack_root: &Path) -> Result<Vec<PackageSource>> {
    let root = if pack_root.is_dir() {
        pack_root.to_path_buf()
    } else {
        match pack_root.parent() {
            Some(parent) => parent.to_path_buf(),
            None => return Ok(Vec::new()),
        }
    };

    // the pack root may itself be one package.
    if is_package_source(&root) {
        return Ok(vec![PackageSource::load(&root)?]);
    }

    let Ok(entries) = std::fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| is_package_source(path))
        .collect();
    // sorted so a pack compiles to the same publish order every time, which keeps an apply
    // reproducible and its logs diffable.
    paths.sort();

    paths.iter().map(|path| PackageSource::load(path)).collect()
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
