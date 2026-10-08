#[cfg(test)]
use reqwest::header::AUTHORIZATION;
use reqwest::Url;
#[cfg(test)]
use runinator_platform::http::bearer_headers;

use crate::{ApiError, Result};

pub(crate) fn join_service_url(base: &str, path: &str) -> Result<Url> {
    let base_url = Url::parse(base).map_err(|source| ApiError::InvalidBaseUrl {
        url: base.to_owned(),
        source,
    })?;
    let trimmed_path = path.trim_start_matches('/');
    runinator_platform::http::join_url(&base_url, trimmed_path).map_err(|source| {
        ApiError::InvalidPath {
            base: base_url.clone(),
            path: trimmed_path.to_owned(),
            source,
        }
    })
}

#[cfg(test)]
#[path = "client_support_tests.rs"]
mod tests;
