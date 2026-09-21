#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ResultMetadata {
    pub name: String,
    #[serde(rename = "type", deserialize_with = "deserialize_type")]
    pub ty: RuninatorType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl ResultMetadata {
    pub fn new(name: impl Into<String>, ty: RuninatorType) -> Self {
        Self {
            name: name.into(),
            ty,
            label: None,
            description: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_type(mut self, ty: RuninatorType) -> Self {
        self.ty = ty;
        self
    }
}
