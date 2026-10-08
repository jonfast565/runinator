use runinator_models::operating_profile::{OperatingProfile, ProfileTransition};

pub enum ProfileTransitionOutcome {
    Active(OperatingProfile),
    Draining(ProfileTransition),
}
