use reqwest::Url;
use runinator_platform::http::RequestSpec;
use serde_json::{Value, json};

use crate::errors::JiraError;

pub enum JiraOperation {
    Search {
        jql: String,
        fields: String,
        max_results: Option<u32>,
        next_page_token: Option<String>,
    },
    Issue {
        key: String,
        fields: Option<String>,
    },
    Comments {
        key: String,
        start_at: u64,
        max_results: u32,
    },
    AddComment {
        key: String,
        body: Value,
    },
    Transition {
        key: String,
        transition_id: String,
        update: Option<Value>,
    },
    Download {
        url: String,
    },
}

impl JiraOperation {
    pub(crate) fn request(self, base_url: &Url) -> Result<RequestSpec, JiraError> {
        use JiraOperation::*;
        match self {
            Search {
                jql,
                fields,
                max_results,
                next_page_token,
            } => {
                let mut spec = RequestSpec::get(
                    base_url
                        .join("rest/api/3/search/jql")
                        .map_err(JiraError::config)?,
                );
                spec.query
                    .extend([("jql".into(), jql), ("fields".into(), fields)]);
                if let Some(value) = max_results {
                    spec.query.push(("maxResults".into(), value.to_string()));
                }
                if let Some(value) = next_page_token {
                    spec.query.push(("nextPageToken".into(), value));
                }
                Ok(spec)
            }
            Issue { key, fields } => {
                let mut spec = RequestSpec::get(
                    base_url
                        .join(&format!("rest/api/3/issue/{key}"))
                        .map_err(JiraError::config)?,
                );
                if let Some(fields) = fields {
                    spec.query.push(("fields".into(), fields));
                }
                Ok(spec)
            }
            Comments {
                key,
                start_at,
                max_results,
            } => {
                let mut spec = RequestSpec::get(
                    base_url
                        .join(&format!("rest/api/3/issue/{key}/comment"))
                        .map_err(JiraError::config)?,
                );
                spec.query.extend([
                    ("startAt".into(), start_at.to_string()),
                    ("maxResults".into(), max_results.to_string()),
                ]);
                Ok(spec)
            }
            AddComment { key, body } => Ok(RequestSpec::post(
                base_url
                    .join(&format!("rest/api/3/issue/{key}/comment"))
                    .map_err(JiraError::config)?,
                body,
            )),
            Transition {
                key,
                transition_id,
                update,
            } => {
                let mut body = json!({ "transition": { "id": transition_id } });
                if let Some(update) = update {
                    body["update"] = update;
                }
                Ok(RequestSpec::post(
                    base_url
                        .join(&format!("rest/api/3/issue/{key}/transitions"))
                        .map_err(JiraError::config)?,
                    body,
                ))
            }
            Download { url } => Ok(RequestSpec::get(
                Url::parse(&url).map_err(JiraError::config)?,
            )),
        }
    }
}
