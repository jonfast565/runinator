#[allow(unused_imports)]
use super::*;

#[derive(Debug, Deserialize)]
pub struct AdapterDraftTestRequest {
    pub draft: AdapterApplyRequest,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body_base64: String,
}

impl Validate for AdapterDraftTestRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        self.draft.validate()?;
        super::adapter_test_request::validate_test_headers(&self.headers)?;
        bounded_text("body_base64", &self.body_base64, 2 * 1024 * 1024)
    }
}
