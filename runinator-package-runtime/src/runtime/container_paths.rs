use crate::{InvocationRequest, errors::INVALID_REQUEST};
use runinator_platform::errors::SendableError;
use runinator_sandbox::{ContainerSpec, LineSink, Mount, Stream};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// Maps only the invocation's explicitly staged directories into the container.
#[derive(Clone, Default)]
pub struct ContainerPaths {
    mounts: Vec<(PathBuf, String)>,
    environment: std::collections::BTreeMap<String, String>,
    sink: Option<Arc<dyn LineSink>>,
}

impl ContainerPaths {
    pub fn new(
        request: &InvocationRequest,
        sink: Option<Arc<dyn LineSink>>,
    ) -> Result<Self, SendableError> {
        let mut paths = Self {
            sink,
            ..Self::default()
        };
        if let Some(value) = request.context.get("request") {
            let host = value
                .decode::<runinator_models::runs::ProviderExecutionRequest>()
                .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
            if !host.events_jsonl_path.is_empty() {
                let effect = Path::new(&host.events_jsonl_path)
                    .parent()
                    .ok_or_else(|| INVALID_REQUEST.error("effect work directory is missing"))?;
                paths.add(effect, "/effect")?;
            }
            if !host.artifact_dir.is_empty() {
                paths.add(Path::new(&host.artifact_dir), "/artifacts")?;
            }
            if let Some(workspace) = host.workspace_path {
                paths.add(Path::new(&workspace), "/workspace")?;
            }
            if let Some(profile) = host.execution_profile {
                paths.add(Path::new(&profile.root), "/profile")?;
                if let Some(home) = profile.home {
                    paths.environment.insert("HOME".into(), home);
                }
                paths.environment.extend(profile.environment);
            }
            paths
                .environment
                .extend(host.credential_injections.environment);
        }
        paths
            .mounts
            .sort_by_key(|(host, _)| std::cmp::Reverse(host.as_os_str().len()));
        Ok(paths)
    }

    fn add(&mut self, host: &Path, target: &str) -> Result<(), SendableError> {
        if !host.is_absolute() || !host.is_dir() {
            return Err(INVALID_REQUEST.error(format!(
                "staged container directory {} is missing or not absolute",
                host.display()
            )));
        }
        if self
            .mounts
            .iter()
            .any(|(parent, _)| host.starts_with(parent))
        {
            return Ok(());
        }
        self.mounts.push((host.to_path_buf(), target.into()));
        Ok(())
    }

    pub fn mounts(&self) -> &[(PathBuf, String)] {
        &self.mounts
    }

    pub fn apply(&self, mut spec: ContainerSpec) -> ContainerSpec {
        for (host, target) in &self.mounts {
            spec = spec.with_mount(Mount::writable(host, target));
        }
        for (name, value) in &self.environment {
            spec = spec.with_env(name, self.to_container(value));
        }
        spec
    }

    pub fn request(&self, request: &InvocationRequest) -> Result<InvocationRequest, SendableError> {
        let mut result = request.clone();
        result.package_path = "/package".into();
        for value in [&mut result.context, &mut result.input] {
            let mut json = serde_json::to_value(&*value)
                .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
            self.map(&mut json, false);
            *value = json.into();
        }
        Ok(result)
    }

    fn map(&self, value: &mut serde_json::Value, to_host: bool) {
        match value {
            serde_json::Value::String(text) => {
                *text = if to_host {
                    self.to_host(text)
                } else {
                    self.to_container(text)
                }
            }
            serde_json::Value::Array(values) => {
                for value in values {
                    self.map(value, to_host);
                }
            }
            serde_json::Value::Object(values) => {
                for value in values.values_mut() {
                    self.map(value, to_host);
                }
            }
            _ => {}
        }
    }

    pub fn to_container(&self, text: &str) -> String {
        for (host, target) in &self.mounts {
            if let Some(mapped) = replace_prefix(text, &host.to_string_lossy(), target) {
                return mapped;
            }
        }
        text.into()
    }
    pub fn to_host(&self, text: &str) -> String {
        for (host, target) in &self.mounts {
            if let Some(mapped) = replace_prefix(text, target, &host.to_string_lossy()) {
                return mapped;
            }
        }
        text.into()
    }

    pub fn output(
        &self,
        value: runinator_models::value::Value,
    ) -> Result<runinator_models::value::Value, SendableError> {
        let mut value = serde_json::to_value(value)
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        self.map(&mut value, true);
        Ok(value.into())
    }
}

impl LineSink for ContainerPaths {
    fn line(&self, stream: Stream, line: &str) {
        let Some(sink) = &self.sink else {
            return;
        };
        if stream != Stream::Stdout {
            sink.line(stream, line);
            return;
        }
        let Ok(mut frame) = serde_json::from_str::<serde_json::Value>(line) else {
            sink.line(stream, line);
            return;
        };
        if frame["protocol"] != 1 {
            sink.line(stream, line);
            return;
        }
        self.map(&mut frame, true);
        match serde_json::to_string(&frame) {
            Ok(line) => sink.line(stream, &line),
            Err(_) => sink.line(Stream::Stderr, "invalid package protocol frame"),
        }
    }
}

fn replace_prefix(text: &str, source: &str, target: &str) -> Option<String> {
    let (prefix, text) = text
        .strip_prefix("file://")
        .map_or(("", text), |path| ("file://", path));
    let suffix = text.strip_prefix(source)?;
    if !suffix.is_empty() && !suffix.starts_with('/') && !suffix.starts_with('\\') {
        return None;
    }
    Some(format!("{prefix}{target}{}", suffix.replace('\\', "/")))
}
