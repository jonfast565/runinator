use crate::errors::GitHubError;
use reqwest::{Method, Url};
use runinator_platform::http::{RequestBody, RequestSpec, join_url};
use serde_json::Value;

pub(super) fn request(
    base: &Url,
    method: Method,
    path: String,
    body: Option<Value>,
) -> Result<RequestSpec, GitHubError> {
    let url = join_url(base, &path).map_err(GitHubError::config)?;
    let mut spec = RequestSpec::new(method, url);
    spec.body = body.map(RequestBody::Json);
    Ok(spec)
}
pub(super) fn get(base: &Url, path: String) -> Result<RequestSpec, GitHubError> {
    request(base, Method::GET, path, None)
}
pub(super) fn post(base: &Url, path: String, body: Value) -> Result<RequestSpec, GitHubError> {
    request(base, Method::POST, path, Some(body))
}
pub(super) fn pagination(spec: &mut RequestSpec, per_page: Option<u32>, page: Option<u32>) {
    for (name, value) in [("per_page", per_page), ("page", page)] {
        if let Some(value) = value {
            spec.query.push((name.into(), value.to_string()));
        }
    }
}
#[cfg(test)]
#[path = "request_spec_tests.rs"]
mod tests;
