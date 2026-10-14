//! staging package code on the worker.
//!
//! an action carrying a `PackageBinding` names code by digest, not by location. before the
//! provider runs, that code has to exist as a directory on this machine — so this downloads the
//! artifact, **verifies the digest against the bytes**, unpacks it, and hands back the path.
//!
//! it lives in the worker rather than the provider on purpose. the provider is given a local path
//! and mounts it; it makes no control-plane calls at all. that split is what lets the same provider
//! run on a host worker, on the desktop agent, or (later) inside a kubernetes job, each of which
//! gets the bytes a different way.
//!
//! Cache entries are keyed by artifact digest. Every hit verifies the staged source tree against
//! its receipt before granting a lease, so tampered source is never silently reused. Downloads run
//! outside filesystem locks; publication rechecks the cache and protects active source leases.

use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use runinator_api::capabilities::{PackageArtifactSource, PackageExportResolver};
use runinator_hash::is_valid_digest;
use runinator_hash::{hex_part, sha256_hex};
use runinator_models::packages::PackageBinding;
use runinator_models::value::{Map, Value};
use runinator_platform::app_data;
use runinator_platform::errors::SendableError;
use std::sync::Arc;
use tracing::debug;

use crate::errors::{
    FUNCTION_BINDING_UNRESOLVED, FUNCTION_STAGING_FAILED, FUNCTION_UNTRUSTED_ARCHIVE,
};

/// the largest package archive that will be staged.
pub const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;

/// Maximum expanded size of one file inside a package archive.
pub const MAX_UNPACKED_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// Maximum aggregate expanded size of a package archive.
pub const MAX_UNPACKED_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

/// Maximum files/directories one package archive may contain.
pub const MAX_ARCHIVE_ENTRIES: usize = 10_000;

/// how much unpacked code one cache may hold before the least recently used entries are evicted.
pub const DEFAULT_CACHE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// where the authored arguments live on a package action.
pub const INPUT_KEY: &str = "input";

/// written last, so a directory without it is a partial unpack rather than a usable cache entry.
const READY_MARKER: &str = ".runinator-staged";

/// stage an action's package and build the parameters the provider reads.
///
/// two things are resolved from the *published* version rather than from anything the dispatch
/// carried: the digest the code is fetched by, and the handler/runtime/limits it runs under. that is
/// what keeps an alias movement from changing how an already-compiled workflow behaves — the
/// binding names an exact version, and this reads that version.
pub async fn prepare_invocation(
    cache: &PackageCache,
    client: &dyn PackageExportResolver,
    binding: &PackageBinding,
    authored: Value,
    context: Value,
) -> Result<PreparedInvocation, SendableError> {
    let target = client
        .resolve_package_export(binding.export_id)
        .await
        .map_err(|err| {
            FUNCTION_BINDING_UNRESOLVED.error(format!(
                "could not resolve {} (export {}): {err}",
                binding.call_path(),
                binding.export_id
            ))
        })?;
    // the binding's digest wins over the resolved one if they ever disagree: the binding is what
    // the workflow was compiled against, and a mismatch means the server answered about different
    // code than the action asked for.
    if target.artifact_digest != binding.artifact_digest
        || target.package_id != binding.package_id
        || target.version != binding.version
        || target.export.id != binding.export_id
        || target.export.version_id != binding.version_id
        || target.export.name != binding.export_name
        || target.export.implementation != binding.implementation
        || target
            .provider
            .as_ref()
            .map(|provider| provider.name.as_str())
            != binding.authoring_provider.as_deref()
    {
        return Err(FUNCTION_BINDING_UNRESOLVED.error(format!(
            "{} resolved to artifact {} but the action pins {}",
            binding.call_path(),
            target.artifact_digest,
            binding.artifact_digest
        )));
    }
    let metadata = target
        .action_metadata()
        .map_err(|error| FUNCTION_BINDING_UNRESOLVED.error(error))?;
    let package_path = cache.stage(&binding.artifact_digest).await?;

    let mut parameters = Map::new();
    parameters.insert(
        runinator_models::packages::INVOKE_IMPLEMENTATION.into(),
        Value::encode(&target.export.implementation)?,
    );
    parameters.insert(
        "package_path".into(),
        Value::String(package_path.to_string_lossy().into_owned()),
    );
    parameters.insert(
        "handler".into(),
        Value::String(target.export.handler.clone()),
    );
    parameters.insert(
        "runtime".into(),
        serde_json::to_value(&target.runtime)
            .map(Value::from)
            .map_err(|error| FUNCTION_BINDING_UNRESOLVED.error(error.to_string()))?,
    );
    parameters.insert(
        "limits".into(),
        serde_json::to_value(&target.export.limits)
            .map(Value::from)
            .map_err(|error| FUNCTION_BINDING_UNRESOLVED.error(error.to_string()))?,
    );
    parameters.insert("input".into(), authored);
    parameters.insert("context".into(), context);
    parameters.insert(
        runinator_models::packages::INVOKE_METADATA.into(),
        serde_json::to_value(metadata)
            .map(Value::from)
            .map_err(|error| FUNCTION_BINDING_UNRESOLVED.error(error.to_string()))?,
    );
    if let Some(provider) = target.provider {
        parameters.insert(
            runinator_models::packages::INVOKE_PROVIDER_METADATA.into(),
            serde_json::to_value(provider)
                .map(Value::from)
                .map_err(|error| FUNCTION_BINDING_UNRESOLVED.error(error.to_string()))?,
        );
    }
    Ok(PreparedInvocation {
        parameters: Value::Object(parameters),
        package: package_path,
    })
}

// unpack a zip into `target`, refusing any entry that would write outside it.
fn unpack(bytes: &[u8], target: &Path) -> Result<(), SendableError> {
    unpack_with_limits(bytes, target, UnpackLimits::default())
}

fn unpack_with_limits(
    bytes: &[u8],
    target: &Path,
    limits: UnpackLimits,
) -> Result<(), SendableError> {
    // staged under a temporary name and renamed, so an interrupted unpack never leaves a directory
    // that looks complete. the ready marker is the second half of that guarantee.
    let staging = target.with_extension(format!("partial-{}", uuid::Uuid::new_v4().simple()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|err| {
        FUNCTION_STAGING_FAILED.error(format!("failed to create staging directory: {err}"))
    })?;

    if let Err(err) = unpack_into(bytes, &staging, limits) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(err);
    }

    let _ = std::fs::remove_dir_all(target);
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::rename(&staging, target).map_err(|err| {
        let _ = std::fs::remove_dir_all(&staging);
        FUNCTION_STAGING_FAILED.error(format!("failed to publish staged package: {err}"))
    })
}

fn unpack_into(bytes: &[u8], staging: &Path, limits: UnpackLimits) -> Result<(), SendableError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|err| {
        FUNCTION_UNTRUSTED_ARCHIVE.error(format!("not a readable archive: {err}"))
    })?;
    if archive.len() > limits.entries {
        return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
            "archive has {} entries, limit is {}",
            archive.len(),
            limits.entries
        )));
    }

    // Validate the complete central directory before writing a byte. The read loop enforces the
    // same byte limits again because an attacker controls the advertised sizes too.
    let mut paths = HashSet::new();
    let mut advertised_total = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|err| {
            FUNCTION_UNTRUSTED_ARCHIVE.error(format!("unreadable archive entry: {err}"))
        })?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "archive entry '{}' escapes the package directory",
                entry.name()
            )));
        };
        let normalized = relative.to_string_lossy().to_ascii_lowercase();
        if !paths.insert(normalized) {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "archive contains duplicate or case-colliding path '{}'",
                relative.display()
            )));
        }
        if entry.is_dir() {
            continue;
        }
        if entry.size() > limits.entry_bytes {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "archive entry '{}' expands to {} bytes, per-entry limit is {}",
                relative.display(),
                entry.size(),
                limits.entry_bytes
            )));
        }
        advertised_total = advertised_total.checked_add(entry.size()).ok_or_else(|| {
            FUNCTION_UNTRUSTED_ARCHIVE.error("archive expanded size overflows u64")
        })?;
        if advertised_total > limits.total_bytes {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "archive expands to more than {} bytes",
                limits.total_bytes
            )));
        }
    }

    let mut remaining = limits.total_bytes;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|err| {
            FUNCTION_UNTRUSTED_ARCHIVE.error(format!("unreadable archive entry: {err}"))
        })?;
        // `enclosed_name` is what rejects `../` and absolute paths: a zip is attacker-controlled
        // input, and an entry that escaped the staging directory would write anywhere the worker
        // can. an entry it refuses fails the staging rather than being skipped, because a package
        // that tried is not one to run a subset of.
        let Some(relative) = entry.enclosed_name() else {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "archive entry '{}' escapes the package directory",
                entry.name()
            )));
        };
        let path = staging.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|err| {
                FUNCTION_STAGING_FAILED.error(format!("failed to create {}: {err}", path.display()))
            })?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                FUNCTION_STAGING_FAILED
                    .error(format!("failed to create {}: {err}", parent.display()))
            })?;
        }
        let read_limit = remaining.min(limits.entry_bytes);
        let mut output = std::fs::File::create(&path).map_err(|err| {
            FUNCTION_STAGING_FAILED.error(format!("failed to create {}: {err}", path.display()))
        })?;
        let copied =
            std::io::copy(&mut (&mut entry).take(read_limit + 1), &mut output).map_err(|err| {
                FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                    "failed to expand archive entry '{}': {err}",
                    path.display()
                ))
            })?;
        if copied > read_limit {
            return Err(FUNCTION_UNTRUSTED_ARCHIVE.error(format!(
                "archive entry '{}' exceeds its remaining expanded-size budget of {read_limit} bytes",
                entry.name()
            )));
        }
        remaining -= copied;
    }
    Ok(())
}

fn last_used(path: &Path) -> SystemTime {
    std::fs::metadata(path.join(READY_MARKER))
        .and_then(|meta| meta.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .filter_map(|entry| entry.ok())
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => directory_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

// rewriting the marker is the portable way to bump its mtime; the payload is one line either way.
fn filetime_touch(path: &Path) -> std::io::Result<()> {
    let contents = std::fs::read(path)?;
    std::fs::write(path, contents)
}

#[cfg(test)]
#[path = "package_cache_tests.rs"]
mod tests;

#[path = "package_cache/package_cache.rs"]
mod cache;
pub use cache::PackageCache;
mod staged_package;
pub use staged_package::StagedPackage;
mod prepared_invocation;
pub use prepared_invocation::PreparedInvocation;

mod unpack_limits;
use unpack_limits::UnpackLimits;
