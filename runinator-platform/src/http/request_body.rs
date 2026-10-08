use super::HttpError;

/// replayable body formats; streaming and multipart bodies use the transport's native types.
#[derive(Clone, PartialEq)]
pub enum RequestBody {
    Json(serde_json::Value),
    Form(Vec<(String, String)>),
    Text(String),
    Bytes(Vec<u8>),
}

impl RequestBody {
    pub fn json(value: &impl serde::Serialize) -> Result<Self, HttpError> {
        serde_json::to_value(value)
            .map(Self::Json)
            .map_err(HttpError::Body)
    }
    pub fn encode(self) -> Result<(Vec<u8>, Option<&'static str>), HttpError> {
        match self {
            Self::Json(value) => serde_json::to_vec(&value)
                .map(|bytes| (bytes, Some("application/json")))
                .map_err(HttpError::Body),
            Self::Form(values) => Ok((
                url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(values)
                    .finish()
                    .into_bytes(),
                Some("application/x-www-form-urlencoded"),
            )),
            Self::Text(value) => Ok((value.into_bytes(), None)),
            Self::Bytes(value) => Ok((value, None)),
        }
    }
}
