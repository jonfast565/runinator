use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TriggerSourceKind {
    Manual,
    Api,
    Cron,
    System,
    WorkerControl,
    Replay,
    Debug,
    Subflow,
    Map,
    Chained,
    /// a member workflow run started as part of a pipeline run.
    Pipeline,
    /// a run of a packaged function's adapter workflow, started by a direct http invocation.
    Function,
    /// a run started from a console cell.
    Console,
}

impl TriggerSourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Api => "api",
            Self::Cron => "cron",
            Self::System => "system",
            Self::WorkerControl => "worker_control",
            Self::Replay => "replay",
            Self::Debug => "debug",
            Self::Subflow => "subflow",
            Self::Map => "map",
            Self::Chained => "chained",
            Self::Pipeline => "pipeline",
            Self::Function => "function",
            Self::Console => "console",
        }
    }
}

impl TryFrom<&str> for TriggerSourceKind {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "manual" => Ok(Self::Manual),
            "api" => Ok(Self::Api),
            "cron" => Ok(Self::Cron),
            "system" => Ok(Self::System),
            "worker_control" => Ok(Self::WorkerControl),
            "replay" => Ok(Self::Replay),
            "debug" => Ok(Self::Debug),
            "subflow" => Ok(Self::Subflow),
            "map" => Ok(Self::Map),
            "chained" => Ok(Self::Chained),
            "pipeline" => Ok(Self::Pipeline),
            "function" => Ok(Self::Function),
            "console" => Ok(Self::Console),
            other => Err(format!("Unknown trigger source kind '{other}'")),
        }
    }
}
