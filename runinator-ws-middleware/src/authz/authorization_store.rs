#[allow(unused_imports)]
use super::*;

pub trait AuthorizationStore:
    AuthStore + RbacStore + ScheduleStore + EngineStore + AutomationStore
{
}

impl<T> AuthorizationStore for T where
    T: AuthStore + RbacStore + ScheduleStore + EngineStore + AutomationStore
{
}
