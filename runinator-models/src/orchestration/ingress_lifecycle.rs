use super::*;

/// The lifecycle state of a correlation-key admission when an ingress event arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngressLifecycle {
    Unbound,
    Active,
    Terminal,
}

impl IngressLifecycle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unbound => "unbound",
            Self::Active => "active",
            Self::Terminal => "terminal",
        }
    }
}
