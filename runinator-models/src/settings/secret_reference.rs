use runinator_platform::encoding::percent_decode;
use uuid::Uuid;

/// an authored secret reference, optionally pinned to its admitted resource UUID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SecretReference {
    pub id: Option<Uuid>,
    pub scope: String,
    pub name: String,
}

impl SecretReference {
    pub fn parse(raw: &str) -> Option<Self> {
        let (id, path) = if let Some(path) = raw.strip_prefix("secret+uuid://") {
            let (id, path) = path.split_once('/')?;
            (Some(Uuid::parse_str(id).ok()?), path)
        } else {
            (None, raw.strip_prefix("secret://")?)
        };
        let (scope, name) = path.split_once('/')?;
        if scope.is_empty() || name.is_empty() {
            return None;
        }
        Some(Self {
            id,
            scope: percent_decode(scope)?,
            name: percent_decode(name)?,
        })
    }
}

#[cfg(test)]
#[path = "secret_reference_tests.rs"]
mod tests;
