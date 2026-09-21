use super::*;

/// runtime routing key stamped on an [`crate::EffectCommand`] by the engine. selects which
/// worker(s) may receive the action.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionTarget {
    /// any general-purpose (non-exclusive) worker.
    #[default]
    Any,
    /// Any worker whose labels include every entry in `selector`, like Kubernetes `nodeSelector`.
    Labels { selector: BTreeMap<String, String> },
    /// exactly one worker replica, identified by its replica id.
    Replica { replica_id: Uuid },
}

impl ActionTarget {
    /// build a label selector target from key/value pairs.
    pub fn labels(selector: impl IntoIterator<Item = (String, String)>) -> Self {
        Self::Labels {
            selector: selector.into_iter().collect(),
        }
    }

    /// true when a consumer presenting `profile` is allowed to receive an action carrying this
    /// target. this is the single matching predicate every routing backend defers to.
    pub fn matches(&self, profile: &ConsumerProfile) -> bool {
        match self {
            // an exclusive consumer (e.g. the desktop) never picks up general-pool work.
            ActionTarget::Any => !profile.exclusive,
            ActionTarget::Labels { selector } => selector
                .iter()
                .all(|(key, value)| profile.labels.get(key).is_some_and(|held| held == value)),
            ActionTarget::Replica { replica_id } => profile.replica_id == Some(*replica_id),
        }
    }
}
