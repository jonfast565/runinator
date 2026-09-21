use super::*;

/// the permission ladder for a resource grant. higher variants subsume lower ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    View,
    Run,
    Edit,
    Own,
}

impl Permission {
    pub fn as_str(&self) -> &'static str {
        match self {
            Permission::View => "view",
            Permission::Run => "run",
            Permission::Edit => "edit",
            Permission::Own => "own",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Option<Self> {
        match raw {
            "view" => Some(Permission::View),
            "run" => Some(Permission::Run),
            "edit" => Some(Permission::Edit),
            "own" => Some(Permission::Own),
            _ => None,
        }
    }

    /// true when this permission is at least as strong as `required`.
    pub fn allows(self, required: Permission) -> bool {
        self >= required
    }
}
