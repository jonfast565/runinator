use super::*;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub(super) enum DynamoQueryType {
    #[default]
    Query,
    Partiql,
}

impl DynamoQueryType {
    pub(super) fn as_str(&self) -> &'static str {
        match self {
            DynamoQueryType::Query => "query",
            DynamoQueryType::Partiql => "partiql",
        }
    }
}
