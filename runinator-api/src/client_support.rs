use reqwest::{
    header::{HeaderMap, HeaderValue, AUTHORIZATION},
    Url,
};

use crate::{ApiError, Result};

pub(crate) fn bearer_headers(token: Option<&str>) -> Option<HeaderMap> {
    let token = token.filter(|token| !token.is_empty())?;
    let value = HeaderValue::from_str(&format!("Bearer {token}")).ok()?;
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, value);
    Some(headers)
}

pub(crate) fn join_service_url(base: &str, path: &str) -> Result<Url> {
    let base_url = Url::parse(base).map_err(|source| ApiError::InvalidBaseUrl {
        url: base.to_owned(),
        source,
    })?;
    let trimmed_path = path.trim_start_matches('/');
    base_url
        .join(trimmed_path)
        .map_err(|source| ApiError::InvalidPath {
            base: base_url.clone(),
            path: trimmed_path.to_owned(),
            source,
        })
}

#[cfg(test)]
#[path = "client_support_tests.rs"]
mod tests;
