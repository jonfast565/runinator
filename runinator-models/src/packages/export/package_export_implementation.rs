use serde::{Deserialize, Serialize};

/// how a verified export supplies its executable source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageExportImplementation {
    #[default]
    Handler,
    InlineCode,
}

impl PackageExportImplementation {
    pub fn is_handler(&self) -> bool {
        matches!(self, Self::Handler)
    }
}
