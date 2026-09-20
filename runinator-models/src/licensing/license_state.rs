#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseState {
    #[default]
    NotRequired,
    Missing,
    Valid,
    Grace,
    Restricted,
    Invalid,
}
