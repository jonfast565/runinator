#[allow(unused_imports)]
use super::*;

/// the pinned identity of one packaged-function call, recorded on the action at compile time.
///
/// this is why moving an alias cannot reach into work that already exists: the binding names a
/// version and an artifact digest, and a workflow revision captures the whole definition, so an old
/// revision keeps calling exactly the code it was compiled against.
///
/// it carries names as well as ids on purpose. decompiling has to render
/// `packages.image_tools.resize(...)` from the action alone, and a decompiler that had to reach
/// into the catalog to do it would produce different text depending on what the catalog currently
/// holds — including nothing at all for a package that has since been deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageBinding {
    #[serde(
        default,
        skip_serializing_if = "crate::packages::PackageExportImplementation::is_handler"
    )]
    pub implementation: super::super::PackageExportImplementation,
    pub package_id: Uuid,
    pub package_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    pub version_id: Uuid,
    pub version: i64,
    pub export_id: Uuid,
    pub export_name: String,
    pub artifact_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authoring_provider: Option<String>,
}

impl PackageBinding {
    pub fn package_path(&self) -> String {
        self.namespace
            .as_ref()
            .map(|namespace| format!("{namespace}.{}", self.package_name))
            .unwrap_or_else(|| self.package_name.clone())
    }

    pub fn canonical_provider_name(&self) -> String {
        super::super::packaged_provider_name(self.namespace.as_deref(), &self.package_name)
    }
    /// True when this binding was produced while compiling a pack that also publishes its package.
    ///
    /// The pack import service must replace it with the real package/version/export UUIDs before
    /// validating and storing the workflow definition.
    pub fn is_provisional(&self) -> bool {
        self.version == PROVISIONAL_PACKAGE_VERSION
    }

    /// the authoring provider name this call was written as, e.g. `packages.image_tools`.
    pub fn provider_name(&self) -> String {
        if let Some(name) = &self.authoring_provider {
            return name.clone();
        }
        super::super::packaged_provider_name(self.namespace.as_deref(), &self.package_name)
    }

    /// the dotted call this binding decompiles back to, e.g. `packages.image_tools.resize`.
    pub fn call_path(&self) -> String {
        format!("{}.{}", self.provider_name(), self.export_name)
    }
}
