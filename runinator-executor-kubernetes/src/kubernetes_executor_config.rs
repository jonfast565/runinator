use crate::errors::CONFIGURATION;
use runinator_platform::{env, errors::SendableError};
use std::{collections::BTreeMap, path::PathBuf};

/// operator-owned backend configuration; package inputs cannot modify cluster privileges.
#[derive(Debug, Clone)]
pub struct KubernetesExecutorConfig {
    pub namespace: String,
    pub build_namespace: String,
    pub registry: String,
    pub registry_http: bool,
    pub runner_image: String,
    pub builder_image: String,
    pub buildctl: PathBuf,
    pub registry_credentials: Option<PathBuf>,
    pub image_pull_secret: Option<String>,
    pub node_selector: BTreeMap<String, String>,
    pub pid_cap: u32,
    pub build_storage_mb: u64,
    pub verified_limits: bool,
}

impl KubernetesExecutorConfig {
    pub fn from_environment() -> Result<Self, SendableError> {
        let required = |key| {
            env::non_empty(key).ok_or_else(|| CONFIGURATION.error(format!("{key} is required")))
        };
        let config = Self {
            namespace: env::non_empty("RUNINATOR_EXECUTOR_NAMESPACE")
                .unwrap_or_else(|| "runinator-executions".into()),
            build_namespace: env::non_empty("RUNINATOR_EXECUTOR_BUILD_NAMESPACE")
                .unwrap_or_else(|| "runinator-builds".into()),
            registry: required("RUNINATOR_EXECUTOR_REGISTRY")?,
            registry_http: env::parse("RUNINATOR_EXECUTOR_REGISTRY_HTTP").unwrap_or(false),
            runner_image: required("RUNINATOR_PACKAGE_RUNNER_IMAGE")?,
            builder_image: required("RUNINATOR_EXECUTOR_BUILDER_IMAGE")?,
            buildctl: env::non_empty("RUNINATOR_EXECUTOR_BUILDCTL")
                .map(PathBuf::from)
                .unwrap_or_else(|| "/usr/local/bin/buildctl".into()),
            registry_credentials: env::non_empty("RUNINATOR_EXECUTOR_REGISTRY_CREDENTIALS")
                .map(PathBuf::from),
            image_pull_secret: env::non_empty("RUNINATOR_EXECUTOR_IMAGE_PULL_SECRET"),
            node_selector: env::non_empty("RUNINATOR_EXECUTOR_NODE_SELECTOR")
                .map(|value| serde_json::from_str(&value))
                .transpose()
                .map_err(|error| {
                    CONFIGURATION.error(format!("invalid executor node selector: {error}"))
                })?
                .unwrap_or_else(|| {
                    BTreeMap::from([("runinator.io/executor".into(), "true".into())])
                }),
            build_storage_mb: env::parse("RUNINATOR_EXECUTOR_BUILD_STORAGE_MB").unwrap_or(16384),
            pid_cap: env::parse("RUNINATOR_EXECUTOR_PID_CAP").unwrap_or(256),
            verified_limits: env::parse("RUNINATOR_EXECUTOR_LIMITS_VERIFIED").unwrap_or(false),
        };
        config.validate()?;
        Ok(config)
    }
    pub fn validate(&self) -> Result<(), SendableError> {
        if self.namespace.is_empty()
            || self.build_namespace.is_empty()
            || self.namespace == self.build_namespace
            || self.registry.is_empty()
            || self.registry.contains(['\n', '\r', ' ', '$', '"', '\\'])
            || self.runner_image.is_empty()
            || self.builder_image.is_empty()
            || self.node_selector.is_empty()
            || self.pid_cap == 0
            || self.build_storage_mb == 0
            || !self.verified_limits
        {
            return Err(CONFIGURATION.error("configure separate execution/build namespaces, images, registry, a verified executor node selector and PID/network limits"));
        }
        if self
            .node_selector
            .get("kubernetes.io/os")
            .is_some_and(|value| value != "linux")
            || self
                .node_selector
                .get("kubernetes.io/arch")
                .is_some_and(|value| !matches!(value.as_str(), "amd64" | "arm64"))
        {
            return Err(
                CONFIGURATION.error("Kubernetes executors require a Linux amd64 or arm64 pool")
            );
        }
        let (host, repository, tag) = crate::registry::reference(&self.registry)?;
        if self.registry != format!("{host}/{repository}") || tag != "latest" {
            return Err(CONFIGURATION.error(
                "executor registry must be an explicit registry/repository without a tag or digest",
            ));
        }
        crate::registry::reference(&self.runner_image)?;
        crate::registry::reference(&self.builder_image)?;
        if !self.buildctl.is_absolute() || !self.buildctl.is_file() {
            return Err(CONFIGURATION.error(
                "RUNINATOR_EXECUTOR_BUILDCTL must name an installed absolute buildctl executable",
            ));
        }
        Ok(())
    }
}
