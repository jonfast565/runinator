#[allow(unused_imports)]
use super::*;

pub trait BackgroundEngineStore:
    EngineStore
    + WorkflowVmStore
    + RunStore
    + runinator_store::roles::AiUsageStore
    + runinator_store::roles::FileStore
    + NotificationStore
    + runinator_store::roles::PackageStore
    + ReplicaStore
    + OrgStore
    + ScheduleStore
    + DefinitionStore
    + IngressStore
    + WorkspaceStore
    + runinator_store::roles::DurableWorkspaceStore
    + OrchestrationStore
    + SettingStore
    + DeliveryStore
    + RbacStore
    + AuthStore
{
}

impl<T> BackgroundEngineStore for T where
    T: EngineStore
        + WorkflowVmStore
        + RunStore
        + runinator_store::roles::AiUsageStore
        + runinator_store::roles::FileStore
        + NotificationStore
        + runinator_store::roles::PackageStore
        + ReplicaStore
        + OrgStore
        + ScheduleStore
        + DefinitionStore
        + IngressStore
        + WorkspaceStore
        + runinator_store::roles::DurableWorkspaceStore
        + OrchestrationStore
        + SettingStore
        + DeliveryStore
        + RbacStore
        + AuthStore
{
}
