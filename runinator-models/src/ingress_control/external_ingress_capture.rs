use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "outcome", content = "record", rename_all = "snake_case")]
pub enum ExternalIngressCapture {
    Stored(ExternalIngressRecord),
    Duplicate(ExternalIngressRecord),
    Full,
}
