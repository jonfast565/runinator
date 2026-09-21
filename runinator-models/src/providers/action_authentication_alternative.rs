use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionAuthenticationAlternative {
    Secrets {
        parameters: Vec<String>,
    },
    ExecutionProfile,
    /// the login already present on the machine the action executes on, such as an authenticated
    /// `gh` or `claude` CLI. it is a fallback rather than a selectable method: it applies only when
    /// no stored secret and no execution profile were supplied, so it never collides with one.
    LocalMachine,
}

impl ActionAuthenticationAlternative {
    pub fn secrets(parameters: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::Secrets {
            parameters: parameters.into_iter().map(Into::into).collect(),
        }
    }
}
