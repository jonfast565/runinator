use reqwest::{Method, Url};
use serde_json::Value;

pub(crate) struct RequestSpec {
    pub(crate) method: Method,
    pub(crate) url: Url,
    pub(crate) query: Vec<(String, String)>,
    pub(crate) body: Option<Value>,
}

pub(super) fn get(url: Url) -> RequestSpec {
    RequestSpec {
        method: Method::GET,
        url,
        query: Vec::new(),
        body: None,
    }
}
pub(super) fn post(url: Url, body: Value) -> RequestSpec {
    RequestSpec {
        method: Method::POST,
        url,
        query: Vec::new(),
        body: Some(body),
    }
}
