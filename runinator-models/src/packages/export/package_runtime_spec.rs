#[allow(unused_imports)]
use super::*;

/// The host or container environment and preparation commands for a source package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRuntimeSpec {
    /// A language runtime, such as pinned `python3.14.7`, verified during first-use preparation.
    /// Changing this specification requires publishing a new immutable package version.
    pub runtime: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sdk: Option<super::PackageSdkSpec>,
    /// An explicit container image, overriding the language adapter's default image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default)]
    pub execution: super::PackageExecutionMode,
    /// argv for a language-neutral executable; empty selects the language adapter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    /// dependency installation and compilation, cached before invocation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepare: Vec<Vec<String>>,
}

impl PackageRuntimeSpec {
    pub fn validate(&self) -> Result<(), runinator_platform::validation::ValidationError> {
        use runinator_platform::validation::{ValidationError, optional_text, required_text};
        required_text("runtime.runtime", &self.runtime, 255)?;
        if let Some(sdk) = &self.sdk {
            required_text("runtime.sdk.version", &sdk.version, 255)?;
        }
        optional_text("runtime.image", self.image.as_deref(), 2048)?;
        for (index, command) in self
            .prepare
            .iter()
            .chain(std::iter::once(&self.command))
            .enumerate()
        {
            if command.is_empty() {
                if index < self.prepare.len() {
                    return Err(ValidationError::new(
                        "runtime.prepare",
                        "commands must not be empty",
                    ));
                }
                continue;
            }
            required_text("runtime.command.executable", &command[0], 2048)?;
            if command.iter().any(|argument| argument.contains('\0')) {
                return Err(ValidationError::new(
                    "runtime.command",
                    "arguments must not contain NUL",
                ));
            }
        }
        Ok(())
    }
    pub fn new(runtime: impl Into<String>) -> Self {
        Self {
            runtime: runtime.into(),
            sdk: None,
            image: None,
            execution: Default::default(),
            command: Vec::new(),
            prepare: Vec::new(),
        }
    }
}
