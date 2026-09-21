#[allow(unused_imports)]
use super::*;

#[derive(Deserialize)]
pub struct EvaluateExpressionRequest {
    pub source: String,
    #[serde(default = "default_fragment_kind")]
    pub kind: RexRapFragmentKind,
    #[serde(default)]
    pub context: Value,
}

impl Validate for EvaluateExpressionRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        validate_source("source", &self.source)
    }
}
