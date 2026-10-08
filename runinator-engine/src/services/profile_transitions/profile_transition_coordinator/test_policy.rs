use super::*;
use runinator_models::operating_profile::RuntimePolicySnapshot;

pub(super) struct TestPolicy(pub Mutex<RuntimePolicySnapshot>);
impl ProfilePolicyPort for TestPolicy {
    fn snapshot(&self) -> RuntimePolicySnapshot {
        self.0.lock().unwrap().clone()
    }
    fn publish(
        &self,
        profile: OperatingProfile,
        paused: bool,
        transition: Option<ProfileTransition>,
    ) {
        let mut snapshot = self.0.lock().unwrap();
        snapshot.profile = profile;
        snapshot.admissions_paused = paused;
        snapshot.transition = transition;
    }
}
