use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExecutionProfileSource {
    File {
        path: String,
        target: String,
    },
    Directory {
        path: String,
        #[serde(default = "default_glob")]
        glob: String,
        target: String,
    },
    Command {
        command: ExecutionProfileCommand,
        target: String,
    },
}
