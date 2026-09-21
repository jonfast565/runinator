use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Platform(PlatformRole),
    Organization(crate::orgs::OrgRole),
    Team(TeamRole),
    System(SystemRole),
}

impl Role {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Platform(role) => role.as_str(),
            Self::Organization(role) => role.as_str(),
            Self::Team(role) => role.as_str(),
            Self::System(role) => role.as_str(),
        }
    }

    pub const fn default_permission(self) -> Permission {
        match self {
            Self::Platform(PlatformRole::Admin)
            | Self::Organization(crate::orgs::OrgRole::Owner | crate::orgs::OrgRole::Admin)
            | Self::Team(TeamRole::Owner | TeamRole::Admin) => Permission::Own,
            Self::Platform(PlatformRole::Operator)
            | Self::Organization(crate::orgs::OrgRole::Operator)
            | Self::Team(TeamRole::Operator) => Permission::Edit,
            _ => Permission::View,
        }
    }

    pub fn from_parts(kind: &str, value: &str) -> Option<Self> {
        match kind {
            "platform" => PlatformRole::from_str_lossy(value).map(Self::Platform),
            "organization" => crate::orgs::OrgRole::from_str_lossy(value).map(Self::Organization),
            "team" => TeamRole::from_str_lossy(value).map(Self::Team),
            "system" => SystemRole::from_str_lossy(value).map(Self::System),
            _ => None,
        }
    }

    pub const fn kind_str(self) -> &'static str {
        match self {
            Self::Platform(_) => "platform",
            Self::Organization(_) => "organization",
            Self::Team(_) => "team",
            Self::System(_) => "system",
        }
    }
}
