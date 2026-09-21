use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlEffect {
    Terminate,
    Suspend,
    Resume,
    Supersede,
    Observe,
    Signal,
}
