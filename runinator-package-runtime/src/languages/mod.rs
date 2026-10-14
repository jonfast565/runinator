//! Language adapters provide staged ABI shims, cached preparation, and invocation commands.

mod command_adapter;
pub(crate) mod foreign_adapter;
mod node;
mod python;
mod sdk_adapter;

use runinator_platform::env;
use runinator_platform::errors::SendableError;

use crate::errors::UNKNOWN_RUNTIME;

/// how one language runtime is invoked.
pub trait RuntimeAdapter: Send + Sync {
    fn preparation_executables(&self) -> &'static [&'static str] {
        &[]
    }
    fn container_preparation(&self) -> Vec<Vec<String>> {
        Vec::new()
    }
    /// Every staged helper contributes to the cache identity, including filenames.
    fn preparation_identity(&self) -> Vec<u8> {
        serde_json::to_vec(&(self.shim_filename(), self.shim_source()))
            .expect("static shim identity serializes")
    }
    fn stage(
        &self,
        package: &std::path::Path,
        handler: &str,
        directory: &std::path::Path,
        execution_directory: &str,
    ) -> Result<(), SendableError> {
        let _ = (package, handler, execution_directory);
        std::fs::write(directory.join(self.shim_filename()), self.shim_source())
            .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))
    }
    /// Dependency/compilation commands run once under the preparation lease.
    fn preparation(&self, _adapter_directory: &str, _environment: &str) -> Vec<Vec<String>> {
        Vec::new()
    }
    /// Invoke against the prepared adapter directory.
    fn prepared_command(&self, adapter_directory: &str, _environment: &str) -> Vec<String> {
        self.command(adapter_directory)
    }
    /// the canonical runtime family, e.g. `python`.
    fn family(&self) -> &'static str;
    /// the image used when the manifest names no explicit one.
    fn default_image(&self, version: &str) -> String;
    /// the shim's filename inside the runtime directory.
    fn shim_filename(&self) -> &'static str;
    /// the shim's source.
    fn shim_source(&self) -> &'static str;
    /// the argv that runs the shim, given the runtime directory inside the container.
    fn command(&self, runtime_dir: &str) -> Vec<String>;
}

/// resolve a manifest's `runtime` string, e.g. `python3.13` or `node22`.
///
/// the version is carried through to the default image rather than pinned here, so a package can
/// name a version this build has never heard of and still run.
pub fn adapter_for(runtime: &str) -> Result<(&'static dyn RuntimeAdapter, String), SendableError> {
    let runtime = runtime.trim().to_ascii_lowercase();
    let (family, version) = split_version(&runtime);
    let adapter: &'static dyn RuntimeAdapter = match family {
        "python" | "py" | "python3" => &python::Python,
        "node" | "nodejs" | "javascript" | "js" => &node::Node,
        other => foreign_adapter::resolve(other)
            .ok_or_else(|| UNKNOWN_RUNTIME.error(format!("unsupported runtime '{other}'")))?,
    };
    Ok((adapter, version))
}

/// the image a runtime string resolves to when the manifest names none.
///
/// an operator can repoint a runtime without republishing every package that uses it, through
/// `RUNINATOR_PACKAGE_IMAGE_<FAMILY>` — which is the whole reason a manifest names a runtime rather
/// than an image in the first place.
pub fn default_image(runtime: &str) -> Result<String, SendableError> {
    let (adapter, version) = adapter_for(runtime)?;
    Ok(image_for(adapter, &version))
}

pub(crate) fn image_for(adapter: &dyn RuntimeAdapter, version: &str) -> String {
    let override_key = format!(
        "RUNINATOR_PACKAGE_IMAGE_{}",
        adapter.family().to_uppercase()
    );
    if let Some(image) = env::non_empty(&override_key) {
        return image;
    }
    adapter.default_image(version)
}

// split `python3.13` into ("python", "3.13"); a bare `python` yields an empty version, which each
// adapter turns into its own "latest supported" tag.
fn split_version(runtime: &str) -> (&str, String) {
    let boundary = runtime
        .char_indices()
        .find(|(_, character)| character.is_ascii_digit())
        .map(|(at, _)| at)
        .unwrap_or(runtime.len());
    let (family, version) = runtime.split_at(boundary);
    (family.trim_end_matches('-'), version.to_string())
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

pub(crate) fn adapter_for_request(
    request: &crate::InvocationRequest,
) -> Result<&'static dyn RuntimeAdapter, SendableError> {
    if crate::runtime::foreign_settings(request)?.is_some() {
        let (family, _) = split_version(&request.runtime.runtime);
        return foreign_adapter::resolve(family)
            .ok_or_else(|| UNKNOWN_RUNTIME.error("unsupported foreign code runtime"));
    }
    if let Some(adapter) = sdk_adapter::resolve(&request.runtime)? {
        return Ok(adapter);
    }
    match adapter_for(&request.runtime.runtime) {
        Ok((adapter, _)) => Ok(adapter),
        Err(_) if !request.runtime.command.is_empty() => Ok(&command_adapter::CommandAdapter),
        Err(error) => Err(error),
    }
}

/// The explicit complete-context ABI used by foreign REXRAP code blocks.
pub fn foreign_code_adapter(language: &str) -> Result<&'static dyn RuntimeAdapter, SendableError> {
    foreign_adapter::resolve(language)
        .ok_or_else(|| UNKNOWN_RUNTIME.error("unsupported foreign code language"))
}
