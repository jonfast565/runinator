#[allow(unused_imports)]
use super::*;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdapterTestRequest {
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body_base64: String,
    #[serde(default)]
    pub configuration: Option<Value>,
    #[serde(default)]
    pub authentication: Option<runinator_models::orchestration::AdapterAuthentication>,
}

impl Validate for AdapterTestRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        validate_test_headers(&self.headers)?;
        bounded_text("body_base64", &self.body_base64, 16 * 1024 * 1024)
    }
}

pub(super) fn validate_test_headers(
    headers: &BTreeMap<String, String>,
) -> Result<(), ValidationError> {
    if headers.len() > 128 {
        return Err(ValidationError::new(
            "headers",
            "must contain at most 128 headers",
        ));
    }
    for (name, value) in headers {
        identifier(&format!("headers.{name}"), name)?;
        if value.contains(['\r', '\n']) {
            return Err(ValidationError::new(
                format!("headers.{name}"),
                "must not contain line breaks",
            ));
        }
        bounded_text(&format!("headers.{name}"), value, 8 * 1024)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "adapter_test_request_tests.rs"]
mod tests;
