//! HTTP mechanics shared by clients and servers; policies belong to callers.
use ::http::{
    HeaderMap,
    header::{AUTHORIZATION, HeaderName, HeaderValue},
};
use std::collections::BTreeMap;
#[cfg(feature = "http-async")]
use std::time::Duration;
use url::Url;

mod request_spec;
pub use request_spec::RequestSpec;
mod request_body;
pub use request_body::RequestBody;
mod http_error;
pub use http_error::HttpError;

pub fn header_map<'a>(
    values: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<HeaderMap, HttpError> {
    let mut headers = HeaderMap::new();
    for (name, value) in values {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(HttpError::HeaderName)?;
        let mut value = HeaderValue::from_str(value).map_err(HttpError::HeaderValue)?;
        if matches!(
            name.as_str(),
            "authorization" | "proxy-authorization" | "cookie" | "set-cookie"
        ) {
            value.set_sensitive(true);
        }
        headers.insert(name, value);
    }
    Ok(headers)
}

pub fn bearer_headers(token: Option<&str>) -> Option<HeaderMap> {
    let token = token.filter(|token| !token.is_empty())?;
    let mut value = HeaderValue::from_str(&format!("Bearer {token}")).ok()?;
    value.set_sensitive(true);
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, value);
    Some(headers)
}

pub fn authorization_headers(value: &str) -> Result<HeaderMap, HttpError> {
    header_map([("authorization", value)])
}
pub fn basic_headers(username: &str, password: Option<&str>) -> HeaderMap {
    authorization_headers(&format!(
        "Basic {}",
        crate::encoding::base64_encode(
            format!("{username}:{}", password.unwrap_or_default()).as_bytes()
        )
    ))
    .expect("base64 credentials are valid header text")
}

#[cfg(feature = "http-async")]
pub async fn read_async_json<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
    max: usize,
) -> Result<T, HttpError> {
    let bytes = read_async_limited(response, max).await?;
    serde_json::from_slice(&bytes).map_err(HttpError::Body)
}
#[cfg(feature = "http-blocking")]
pub fn read_blocking_json<T: serde::de::DeserializeOwned>(
    response: reqwest::blocking::Response,
    max: usize,
) -> Result<T, HttpError> {
    let bytes = read_blocking_limited(response, max)?;
    serde_json::from_slice(&bytes).map_err(HttpError::Body)
}

pub fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}
pub fn response_headers(headers: &HeaderMap) -> BTreeMap<String, String> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect()
}
pub fn retry_after_seconds(headers: &HeaderMap) -> Option<u64> {
    header_text(headers, "retry-after")?.parse().ok()
}

/// joins a relative service URL, retaining the URL crate's base-file and absolute-reference rules.
pub fn join_url(base: &Url, path: &str) -> Result<Url, url::ParseError> {
    base.join(path.trim_start_matches('/'))
}

/// appends below the base path, including bases without a trailing slash.
pub fn append_url_path(base: &str, path: &str) -> Result<Url, url::ParseError> {
    let mut url = Url::parse(base)?;
    let trimmed = path.trim_start_matches('/');
    let (path, query) = trimmed
        .split_once('?')
        .map(|(path, query)| (path, Some(query)))
        .unwrap_or((trimmed, None));
    let mut base_path = url.path().to_owned();
    if !base_path.ends_with('/') {
        base_path.push('/');
    }
    url.set_path(&(base_path + path));
    url.set_query(query);
    Ok(url)
}

/// decodes ordered RFC 3986 query pairs, treating plus signs literally.
pub fn decode_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (
                crate::encoding::percent_decode_lossy(name),
                crate::encoding::percent_decode_lossy(value),
            )
        })
        .collect()
}

pub fn status_expected(status: u16, expected: Option<&[u16]>) -> bool {
    match expected {
        None => (200..300).contains(&status),
        Some([]) => true,
        Some(values) => values.contains(&status),
    }
}

#[cfg(feature = "http-async")]
pub fn timed_async_client_builder(
    timeout: Duration,
    connect_timeout: Option<Duration>,
) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder().timeout(timeout);
    match connect_timeout {
        Some(timeout) => builder.connect_timeout(timeout),
        None => builder,
    }
}
#[cfg(feature = "http-blocking")]
pub fn timed_blocking_client_builder(
    timeout: Duration,
    connect_timeout: Option<Duration>,
) -> reqwest::blocking::ClientBuilder {
    let builder = reqwest::blocking::Client::builder().timeout(timeout);
    match connect_timeout {
        Some(timeout) => builder.connect_timeout(timeout),
        None => builder,
    }
}

#[cfg(feature = "http-async")]
pub fn build_async(
    client: &reqwest::Client,
    spec: RequestSpec,
) -> Result<reqwest::Request, HttpError> {
    let (method, url, headers, body, timeout) = spec.into_parts()?;
    let mut builder = client.request(method, url).headers(headers);
    if let Some(body) = body {
        builder = builder.body(body);
    }
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder.build().map_err(HttpError::Request)
}
#[cfg(feature = "http-blocking")]
pub fn build_blocking(
    client: &reqwest::blocking::Client,
    spec: RequestSpec,
) -> Result<reqwest::blocking::Request, HttpError> {
    let (method, url, headers, body, timeout) = spec.into_parts()?;
    let mut builder = client.request(method, url).headers(headers);
    if let Some(body) = body {
        builder = builder.body(body);
    }
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder.build().map_err(HttpError::Request)
}

/// executes one caller-prepared request without adding retries, redirects, or response policy.
#[cfg(feature = "http-async")]
pub async fn send_async(
    client: &reqwest::Client,
    request: reqwest::Request,
) -> Result<reqwest::Response, reqwest::Error> {
    client.execute(request).await
}
#[cfg(feature = "http-blocking")]
pub fn send_blocking(
    client: &reqwest::blocking::Client,
    request: reqwest::blocking::Request,
) -> Result<reqwest::blocking::Response, reqwest::Error> {
    client.execute(request)
}

#[cfg(feature = "http-async")]
pub async fn read_async_limited(
    mut response: reqwest::Response,
    max: usize,
) -> Result<Vec<u8>, HttpError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(HttpError::Request)? {
        if chunk.len() > max.saturating_sub(bytes.len()) {
            return Err(HttpError::ResponseTooLarge(max));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
#[cfg(feature = "http-blocking")]
pub fn read_blocking_limited(
    response: reqwest::blocking::Response,
    max: usize,
) -> Result<Vec<u8>, HttpError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    response
        .take(max.saturating_add(1) as u64)
        .read_to_end(&mut bytes)
        .map_err(HttpError::ResponseRead)?;
    if bytes.len() > max {
        return Err(HttpError::ResponseTooLarge(max));
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;
#[cfg(all(test, feature = "http-blocking"))]
#[path = "http_transport_tests.rs"]
mod transport_tests;

/// executes a native builder with its supplied client, retaining streaming/multipart ownership.
#[cfg(feature = "http-async")]
pub async fn send_async_builder(
    builder: reqwest::RequestBuilder,
) -> Result<reqwest::Response, reqwest::Error> {
    let (client, request) = builder.build_split();
    send_async(&client, request?).await
}
#[cfg(feature = "http-blocking")]
pub fn send_blocking_builder(
    builder: reqwest::blocking::RequestBuilder,
) -> Result<reqwest::blocking::Response, reqwest::Error> {
    let (client, request) = builder.build_split();
    send_blocking(&client, request?)
}

/// Transport errors, request timeouts, throttling, and server errors count as outbound failures.
#[cfg(feature = "http-async")]
pub fn transient_async_failure(result: &Result<reqwest::Response, reqwest::Error>) -> bool {
    match result {
        Ok(response) => {
            response.status() == reqwest::StatusCode::REQUEST_TIMEOUT
                || response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
                || response.status().is_server_error()
        }
        Err(_) => true,
    }
}
