use runinator_engine::services::ProfilePolicyPort;
use runinator_models::operating_profile::{
    OperatingProfile, ProfileTransition, RuntimePolicySnapshot,
};
use runinator_ws_middleware::RuntimePolicy;
use std::sync::Arc;

/// connects engine lifecycle decisions to the host's middleware snapshot and edge watch.
pub struct ProfilePolicyAdapter(pub Arc<RuntimePolicy>);
impl ProfilePolicyPort for ProfilePolicyAdapter {
    fn snapshot(&self) -> RuntimePolicySnapshot {
        self.0.snapshot()
    }
    fn publish(
        &self,
        profile: OperatingProfile,
        paused: bool,
        transition: Option<ProfileTransition>,
    ) {
        self.0.publish_profile_state(profile, paused, transition);
    }
}
