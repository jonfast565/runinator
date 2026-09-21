#[allow(unused_imports)]
use super::*;

pub trait WorkflowIngressStore:
    EngineStore
    + WorkflowVmStore
    + RunStore
    + ScheduleStore
    + FileStore
    + AuthStore
    + RbacStore
    + IngressStore
    + OrchestrationStore
{
}

impl<T> WorkflowIngressStore for T where
    T: EngineStore
        + WorkflowVmStore
        + RunStore
        + ScheduleStore
        + FileStore
        + AuthStore
        + RbacStore
        + IngressStore
        + OrchestrationStore
{
}
