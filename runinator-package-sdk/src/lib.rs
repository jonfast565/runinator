//! Versioned authoring SDK sources embedded into immutable package archives.
include!(concat!(env!("OUT_DIR"), "/python_sdk.rs"));
include!(concat!(env!("OUT_DIR"), "/bundles.rs"));
include!(concat!(env!("OUT_DIR"), "/templates.rs"));
mod scaffold;
pub use scaffold::scaffold;

pub const SDK_VERSION: &str = "1.0.0";

/// Resolve a bundled SDK; published archives retain these exact source bytes.
pub fn files(family: &str, version: &str) -> Option<&'static [(&'static str, &'static [u8])]> {
    if version != SDK_VERSION {
        return None;
    }
    if family == "python" {
        return Some(PYTHON_FILES);
    }
    BUNDLES
        .iter()
        .find(|(name, _)| *name == family)
        .map(|(_, files)| *files)
}

/// Python preserves its automatic SDK; other languages opt in with a pinned version.
pub fn runtime_files(
    runtime: &runinator_models::packages::PackageRuntimeSpec,
) -> Result<&'static [(&'static str, &'static [u8])], &'static str> {
    let name = runtime.runtime.trim().to_ascii_lowercase();
    let family = name
        .split(|c: char| c.is_ascii_digit())
        .next()
        .unwrap_or("")
        .trim_end_matches('-');
    let language = runinator_models::foreign_languages::ForeignLanguage::parse(family);
    let version = match &runtime.sdk {
        Some(sdk) => sdk.version.as_str(),
        None if language == Some(runinator_models::foreign_languages::ForeignLanguage::Python) => {
            SDK_VERSION
        }
        None => return Ok(&[]),
    };
    let language = language.ok_or("SDK requires a supported package language")?;
    files(language.canonical(), version).ok_or("unsupported package SDK version or language")
}
