use super::*;

/// The action to take when the operator closes the main window after opting out of the exit
/// confirmation. `None` means continue asking.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowCloseAction {
    HideToTray,
    Exit,
}
