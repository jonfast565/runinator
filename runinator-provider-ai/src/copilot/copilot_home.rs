#[allow(unused_imports)]
use super::*;

pub(super) struct CopilotHome {
    pub(super) path: Option<PathBuf>,
}

impl CopilotHome {
    pub(super) fn prepare(
        request: &ProviderExecutionRequest,
        params: &CopilotParams,
    ) -> Result<Self, SendableError> {
        let path = match (
            request.workspace_path.as_deref(),
            params.session_slot.as_deref(),
        ) {
            (Some(workspace), Some(slot)) => {
                let git = Path::new(workspace).join(".git");
                if !git.is_dir() {
                    return Err(
                        COPILOT_INPUT.error("persistent Copilot sessions require a Git workspace")
                    );
                }
                Some(git.join("runinator").join("copilot").join(slot))
            }
            _ => None,
        };
        if let Some(path) = path.as_deref() {
            fs::create_dir_all(path).map_err(|error| COPILOT_INPUT.error(error))?;
        }
        Ok(Self { path })
    }

    fn manifest(&self) -> Option<PathBuf> {
        self.path
            .as_ref()
            .map(|path| path.join("runinator-session.json"))
    }

    pub(super) fn load_session(&self) -> Result<Option<String>, SendableError> {
        let Some(manifest) = self.manifest().filter(|path| path.is_file()) else {
            return Ok(None);
        };
        let value: Value = serde_json::from_slice(&fs::read(manifest)?)
            .map_err(|error| COPILOT_PROTOCOL.error(error))?;
        Ok(value
            .get("session_id")
            .and_then(Value::as_str)
            .map(str::to_owned))
    }

    pub(super) fn save_session(&self, session_id: Option<&str>) -> Result<(), SendableError> {
        let (Some(manifest), Some(session_id)) = (self.manifest(), session_id) else {
            return Ok(());
        };
        fs::write(
            manifest,
            serde_json::to_vec(&json!({ "session_id": session_id }))?,
        )?;
        Ok(())
    }
}

pub(super) fn resolved_session(
    params: &CopilotParams,
    home: &CopilotHome,
) -> Result<Option<String>, SendableError> {
    Ok(params.resume_session.clone().or(home.load_session()?))
}
