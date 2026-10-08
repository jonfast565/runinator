use std::time::Duration;

use reqwest::Url;
use runinator_platform::http::{self, RequestSpec};
use serde_json::{Value, json};

use crate::{JiraCredentials, JiraOperation, errors::JiraError, validate_base_url};

#[derive(Clone)]
pub struct AsyncJiraClient {
    base_url: Url,
    credentials: JiraCredentials,
    client: reqwest::Client,
}

impl AsyncJiraClient {
    pub fn new(
        base_url: &str,
        credentials: JiraCredentials,
        timeout: Duration,
    ) -> Result<Self, JiraError> {
        let base_url = validate_base_url(base_url)?;
        let client = http::timed_async_client_builder(timeout, None)
            .build()
            .map_err(JiraError::request)?;
        Ok(Self {
            base_url,
            credentials,
            client,
        })
    }

    pub async fn execute(&self, operation: JiraOperation) -> Result<Value, JiraError> {
        let spec = operation.request(&self.base_url)?;
        let (status, text, retry_after) = self.send(spec).await?;
        if !(200..300).contains(&status) {
            return Err(JiraError::status(status, text, retry_after));
        }
        if text.trim().is_empty() {
            return Ok(json!({ "status": status }));
        }
        serde_json::from_str(&text).map_err(JiraError::json)
    }

    pub async fn download(&self, url: String) -> Result<Vec<u8>, JiraError> {
        let mut spec = JiraOperation::Download { url }.request(&self.base_url)?;
        spec.headers = http::basic_headers(&self.credentials.email, Some(&self.credentials.token));
        let request = http::build_async(&self.client, spec).map_err(JiraError::http)?;
        let response = http::send_async(&self.client, request)
            .await
            .map_err(JiraError::request)?;
        let retry_after = http::retry_after_seconds(response.headers());
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            let body = response.text().await.unwrap_or_default();
            return Err(JiraError::status(status, body, retry_after));
        }
        Ok(response.bytes().await.map_err(JiraError::request)?.to_vec())
    }

    async fn send(&self, spec: RequestSpec) -> Result<(u16, String, Option<u64>), JiraError> {
        let mut spec = spec;
        spec.headers = http::basic_headers(&self.credentials.email, Some(&self.credentials.token));
        let request = http::build_async(&self.client, spec).map_err(JiraError::http)?;
        let response = http::send_async(&self.client, request)
            .await
            .map_err(JiraError::request)?;
        let retry_after = http::retry_after_seconds(response.headers());
        let status = response.status().as_u16();
        let text = response.text().await.map_err(JiraError::request)?;
        Ok((status, text, retry_after))
    }
}

#[cfg(test)]
#[path = "async_jira_client_tests.rs"]
mod tests;
