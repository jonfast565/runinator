use super::*;

/// the kind of resource a grant targets. workflows are the primary owned object; their runs and
/// sub-resources inherit the parent workflow's permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceType {
    Workflow,
    Pipeline,
    FunctionPackage,
    ConsoleSession,
    Workspace,
    Setting,
    ExecutionProfile,
    OrchestrationAdapter,
    LibraryFile,
    NotificationPolicy,
}

impl ResourceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ResourceType::Workflow => "workflow",
            ResourceType::Pipeline => "pipeline",
            ResourceType::FunctionPackage => "function_package",
            ResourceType::ConsoleSession => "console_session",
            ResourceType::Workspace => "workspace",
            ResourceType::Setting => "setting",
            ResourceType::ExecutionProfile => "execution_profile",
            ResourceType::OrchestrationAdapter => "orchestration_adapter",
            ResourceType::LibraryFile => "library_file",
            ResourceType::NotificationPolicy => "notification_policy",
        }
    }

    pub fn from_str_lossy(value: &str) -> Option<Self> {
        match value {
            "workflow" => Some(Self::Workflow),
            "pipeline" => Some(Self::Pipeline),
            "function_package" => Some(Self::FunctionPackage),
            "console_session" => Some(Self::ConsoleSession),
            "workspace" => Some(Self::Workspace),
            "setting" => Some(Self::Setting),
            "execution_profile" => Some(Self::ExecutionProfile),
            "orchestration_adapter" => Some(Self::OrchestrationAdapter),
            "library_file" => Some(Self::LibraryFile),
            "notification_policy" => Some(Self::NotificationPolicy),
            _ => None,
        }
    }
}
