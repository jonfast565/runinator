use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use runinator_models::bundles::SettingsBundle;
use runinator_models::packages::NewPackageVersion;
use runinator_models::pipelines::PipelineBundle;
use runinator_models::workflows::WorkflowBundle;
use zip::write::SimpleFileOptions;

use super::{
    FORMAT_ENTRY, FORMAT_VERSION, PACKAGE_ARTIFACT_PREFIX, PACKAGES_ENTRY, PIPELINES_ENTRY,
    PackError, SETTINGS_ENTRY, WORKFLOWS_ENTRY, validate_namespaced_pack,
};

/// what goes into a pack zip.
///
/// a builder rather than more positional arguments: the writers already passed three `Option`s in a
/// fixed order, and a fourth and fifth would make every call site a puzzle about which `None` meant
/// what.
#[derive(Default)]
pub struct PackBuilder<'a> {
    pub(super) workflows: Option<&'a WorkflowBundle>,
    pub(super) settings: Option<&'a SettingsBundle>,
    pub(super) pipelines: Option<&'a PipelineBundle>,
    pub(super) packages: Vec<NewPackageVersion>,
    pub(super) package_artifacts: BTreeMap<String, Vec<u8>>,
}

impl<'a> PackBuilder<'a> {
    pub fn new(workflows: &'a WorkflowBundle) -> Self {
        Self {
            workflows: Some(workflows),
            ..Self::default()
        }
    }

    pub fn settings(mut self, settings: Option<&'a SettingsBundle>) -> Self {
        self.settings = settings;
        self
    }

    pub fn pipelines(mut self, pipelines: Option<&'a PipelineBundle>) -> Self {
        self.pipelines = pipelines;
        self
    }

    pub fn packages(mut self, packages: Vec<NewPackageVersion>) -> Self {
        self.packages = packages;
        self
    }

    /// carry one function archive, keyed by its digest.
    pub fn package_artifact(mut self, digest: impl Into<String>, bytes: Vec<u8>) -> Self {
        self.package_artifacts.insert(digest.into(), bytes);
        self
    }

    pub fn build(self) -> Result<Vec<u8>, PackError> {
        let workflows = self
            .workflows
            .ok_or_else(|| -> PackError { "pack must carry a workflow bundle".into() })?;
        validate_namespaced_pack(workflows, self.pipelines, &self.packages)?;
        let mut buffer = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(Cursor::new(&mut buffer));
            // stored (uncompressed) keeps the zip backend dependency-free. note function archives
            // are already deflate-free zips of their own, so nesting them costs nothing here.
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            write_json_entry(
                &mut zip,
                FORMAT_ENTRY,
                &serde_json::json!({"format":"runinator-pack", "version":FORMAT_VERSION}),
                options,
            )?;
            write_json_entry(&mut zip, WORKFLOWS_ENTRY, workflows, options)?;
            if let Some(settings) = self.settings {
                write_json_entry(&mut zip, SETTINGS_ENTRY, settings, options)?;
            }
            if let Some(pipelines) = self.pipelines.filter(|p| !p.pipelines.is_empty()) {
                write_json_entry(&mut zip, PIPELINES_ENTRY, pipelines, options)?;
            }
            if !self.packages.is_empty() {
                write_json_entry(&mut zip, PACKAGES_ENTRY, &self.packages, options)?;
            }
            for (digest, bytes) in &self.package_artifacts {
                let hex = runinator_hash::hex_part(digest);
                zip.start_file(format!("{PACKAGE_ARTIFACT_PREFIX}{hex}.zip"), options)?;
                zip.write_all(bytes)?;
            }
            zip.finish()?;
        }
        Ok(buffer)
    }
}

fn write_json_entry(
    zip: &mut zip::ZipWriter<Cursor<&mut Vec<u8>>>,
    name: &str,
    value: &impl serde::Serialize,
    options: SimpleFileOptions,
) -> Result<(), PackError> {
    zip.start_file(name, options)?;
    zip.write_all(&serde_json::to_vec(value)?)?;
    Ok(())
}
