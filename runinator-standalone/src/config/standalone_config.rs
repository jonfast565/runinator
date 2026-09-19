#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandaloneConfig {
    pub state_dir: PathBuf,
    #[serde(default)]
    pub profile: runinator_models::operating_profile::OperatingProfile,
    pub database: String,
    pub sqlite_path: PathBuf,
    pub database_url: Option<String>,
    pub workers: u32,
    pub engines: u32,
    pub wakers: u32,
    pub worker_concurrency: usize,
    pub engine_concurrency: usize,
    pub api_port: u16,
    pub broker_port: u16,
    pub blob_port: u16,
    pub adapter_port: u16,
    pub auth_enabled: bool,
    pub desktop_agent: bool,
    pub packs: Vec<PathBuf>,
    #[serde(default)]
    pub ctl_path: Option<PathBuf>,
}

impl StandaloneConfig {
    pub(super) fn validate_profile(
        &mut self,
        auth_override: Option<bool>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        use runinator_models::operating_profile::OperatingProfile;

        if self.profile == OperatingProfile::Distributed {
            return Err(
                "runinator-standalone supports only personal and team operating profiles".into(),
            );
        }
        let expected_auth = self.profile.authentication_required();
        if let Some(value) = auth_override
            && value != expected_auth
        {
            return Err(format!(
                "the {} operating profile requires RUNINATOR_AUTH_ENABLED={expected_auth}",
                self.profile
            )
            .into());
        }
        if self.profile == OperatingProfile::Team
            && !matches!(self.database.as_str(), "sqlite" | "postgres")
        {
            return Err("the team operating profile supports sqlite or postgres".into());
        }
        self.auth_enabled = expected_auth;
        Ok(())
    }

    pub(super) fn resolve_paths(
        &mut self,
        base: &std::path::Path,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        validate_wsl_path(&self.state_dir)?;
        validate_wsl_path(&self.sqlite_path)?;
        self.state_dir = absolute_from(base, self.state_dir.clone());
        self.sqlite_path = absolute_from(base, self.sqlite_path.clone());
        for pack in &mut self.packs {
            validate_wsl_path(pack)?;
            *pack = absolute_from(base, pack.clone());
            if !pack.exists() {
                return Err(
                    format!("standalone pack path does not exist: {}", pack.display()).into(),
                );
            }
        }
        if let Some(path) = &mut self.ctl_path {
            validate_wsl_path(path)?;
            *path = absolute_from(base, path.clone());
        }
        Ok(())
    }
}
