#[cfg(feature = "http-async")]
use super::HttpError;
use super::RequestBody;
#[cfg(feature = "http-async")]
use ::http::header::{CONTENT_TYPE, HeaderValue};
use ::http::{HeaderMap, Method};
use std::time::Duration;
use url::Url;

#[cfg(feature = "http-async")]
type RequestParts = (Method, Url, HeaderMap, Option<Vec<u8>>, Option<Duration>);

/// a resolved request shared by blocking and async transports.
#[derive(Clone)]
pub struct RequestSpec {
    pub method: Method,
    pub url: Url,
    pub query: Vec<(String, String)>,
    pub headers: HeaderMap,
    pub body: Option<RequestBody>,
    pub timeout: Option<Duration>,
}

impl RequestSpec {
    pub fn new(method: Method, url: Url) -> Self {
        Self {
            method,
            url,
            query: Vec::new(),
            headers: HeaderMap::new(),
            body: None,
            timeout: None,
        }
    }
    pub fn get(url: Url) -> Self {
        Self::new(Method::GET, url)
    }
    pub fn post(url: Url, body: serde_json::Value) -> Self {
        let mut spec = Self::new(Method::POST, url);
        spec.body = Some(RequestBody::Json(body));
        spec
    }
    pub fn resolved_url(&self) -> Url {
        let mut url = self.url.clone();
        if !self.query.is_empty() {
            url.query_pairs_mut().extend_pairs(self.query.iter());
        }
        url
    }
    #[cfg(feature = "http-async")]
    pub(super) fn into_parts(self) -> Result<RequestParts, HttpError> {
        let url = self.resolved_url();
        let mut headers = self.headers;
        let body = match self.body {
            None => None,
            Some(body) => {
                let (bytes, content_type) = body.encode()?;
                if let Some(content_type) = content_type {
                    headers
                        .entry(CONTENT_TYPE)
                        .or_insert(HeaderValue::from_static(content_type));
                }
                Some(bytes)
            }
        };
        Ok((self.method, url, headers, body, self.timeout))
    }
}
