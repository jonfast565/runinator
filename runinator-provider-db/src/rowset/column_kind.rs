use super::*;

/// the coarse shape of a column, derived from the driver's type info. deliberately small: it
/// describes what the json value looks like, not the engine's native type name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnKind {
    String,
    Integer,
    Number,
    Boolean,
    Datetime,
    Json,
    Binary,
    Null,
    Unknown,
}
