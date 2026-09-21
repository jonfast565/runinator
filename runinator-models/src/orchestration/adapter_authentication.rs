use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AdapterAuthentication {
    Secrets {
        #[serde(default)]
        secret_bindings: BTreeMap<String, Uuid>,
    },
    ExecutionProfile {
        profile: crate::execution_profiles::ExecutionProfileBinding,
        required_labels: BTreeMap<String, String>,
        /// Scopes frozen from adapter-kind metadata when this revision is authored.
        #[serde(default)]
        required_scopes: Vec<String>,
    },
}

impl Default for AdapterAuthentication {
    fn default() -> Self {
        Self::Secrets {
            secret_bindings: BTreeMap::new(),
        }
    }
}

impl AdapterAuthentication {
    pub fn kind(&self) -> AdapterAuthenticationKind {
        match self {
            Self::Secrets { .. } => AdapterAuthenticationKind::Secrets,
            Self::ExecutionProfile { .. } => AdapterAuthenticationKind::ExecutionProfile,
        }
    }

    pub fn secret_bindings(&self) -> Option<&BTreeMap<String, Uuid>> {
        match self {
            Self::Secrets { secret_bindings } => Some(secret_bindings),
            Self::ExecutionProfile { .. } => None,
        }
    }

    pub fn execution_profile(&self) -> Option<&crate::execution_profiles::ExecutionProfileBinding> {
        match self {
            Self::ExecutionProfile { profile, .. } => Some(profile),
            Self::Secrets { .. } => None,
        }
    }
}
