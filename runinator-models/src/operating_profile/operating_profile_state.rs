#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperatingProfileState {
    pub current: OperatingProfile,
    pub ever_collaborative: bool,
}

impl OperatingProfileState {
    pub const fn new(profile: OperatingProfile) -> Self {
        Self {
            current: profile,
            ever_collaborative: profile.authentication_required(),
        }
    }
}
