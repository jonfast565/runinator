use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    #[serde(rename = "resource:view")]
    View,
    #[serde(rename = "resource:run")]
    Run,
    #[serde(rename = "resource:edit")]
    Edit,
    #[serde(rename = "resource:own")]
    Own,
    #[serde(rename = "members:manage")]
    MembersManage,
    #[serde(rename = "roles:manage")]
    RolesManage,
    #[serde(rename = "credentials:manage")]
    CredentialsManage,
    #[serde(rename = "secrets:read")]
    SecretsRead,
    #[serde(rename = "secrets:write")]
    SecretsWrite,
    #[serde(rename = "billing:manage")]
    BillingManage,
    #[serde(rename = "audit:read")]
    AuditRead,
    #[serde(rename = "deadletters:read")]
    DeadLettersRead,
    #[serde(rename = "nodes:operate")]
    NodesOperate,
    #[serde(rename = "schedules:manage")]
    SchedulesManage,
    #[serde(rename = "notifications:manage")]
    NotificationsManage,
    #[serde(rename = "functions:manage")]
    FunctionsManage,
    #[serde(rename = "console:use")]
    ConsoleUse,
    #[serde(rename = "catalog:manage")]
    CatalogManage,
    #[serde(rename = "agents:enroll")]
    AgentsEnroll,
    #[serde(rename = "system:engine")]
    EngineOperate,
    #[serde(rename = "system:worker")]
    WorkerOperate,
    #[serde(rename = "system:waker")]
    WakerOperate,
    #[serde(rename = "system:agent")]
    AgentOperate,
    #[serde(rename = "system:replica")]
    ReplicaOperate,
}

impl Action {
    pub const ALL: &'static [Self] = &[
        Self::View,
        Self::Run,
        Self::Edit,
        Self::Own,
        Self::MembersManage,
        Self::RolesManage,
        Self::CredentialsManage,
        Self::SecretsRead,
        Self::SecretsWrite,
        Self::BillingManage,
        Self::AuditRead,
        Self::DeadLettersRead,
        Self::NodesOperate,
        Self::SchedulesManage,
        Self::NotificationsManage,
        Self::FunctionsManage,
        Self::ConsoleUse,
        Self::CatalogManage,
        Self::AgentsEnroll,
        Self::EngineOperate,
        Self::WorkerOperate,
        Self::WakerOperate,
        Self::AgentOperate,
        Self::ReplicaOperate,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::View => "resource:view",
            Self::Run => "resource:run",
            Self::Edit => "resource:edit",
            Self::Own => "resource:own",
            Self::MembersManage => "members:manage",
            Self::RolesManage => "roles:manage",
            Self::CredentialsManage => "credentials:manage",
            Self::SecretsRead => "secrets:read",
            Self::SecretsWrite => "secrets:write",
            Self::BillingManage => "billing:manage",
            Self::AuditRead => "audit:read",
            Self::DeadLettersRead => "deadletters:read",
            Self::NodesOperate => "nodes:operate",
            Self::SchedulesManage => "schedules:manage",
            Self::NotificationsManage => "notifications:manage",
            Self::FunctionsManage => "functions:manage",
            Self::ConsoleUse => "console:use",
            Self::CatalogManage => "catalog:manage",
            Self::AgentsEnroll => "agents:enroll",
            Self::EngineOperate => "system:engine",
            Self::WorkerOperate => "system:worker",
            Self::WakerOperate => "system:waker",
            Self::AgentOperate => "system:agent",
            Self::ReplicaOperate => "system:replica",
        }
    }
}
