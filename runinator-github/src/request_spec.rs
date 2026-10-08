use reqwest::Method;
use serde_json::Value;

pub(crate) struct RequestSpec {
    pub(crate) method: Method,
    pub(crate) path: String,
    pub(crate) query: Vec<(String, String)>,
    pub(crate) body: Option<Value>,
}

pub(super) fn request(method: Method, path: String, body: Option<Value>) -> RequestSpec {
    RequestSpec {
        method,
        path,
        query: Vec::new(),
        body,
    }
}

pub(super) fn get(path: String) -> RequestSpec {
    request(Method::GET, path, None)
}
pub(super) fn post(path: String, body: Value) -> RequestSpec {
    request(Method::POST, path, Some(body))
}

impl RequestSpec {
    pub(super) fn pagination(&mut self, per_page: Option<u32>, page: Option<u32>) {
        for (name, value) in [("per_page", per_page), ("page", page)] {
            let Some(value) = value else {
                continue;
            };
            self.query.push((name.into(), value.to_string()));
        }
    }
}

#[cfg(test)]
#[path = "request_spec_tests.rs"]
mod tests;
