use crate::errors::{self, ErrorDescriptor};
use std::{error::Error, fmt};

/// transport-neutral construction errors and optional transport failures.
#[derive(Debug)]
pub enum HttpError {
    HeaderName(::http::header::InvalidHeaderName),
    HeaderValue(::http::header::InvalidHeaderValue),
    Body(serde_json::Error),
    #[cfg(feature = "http-async")]
    Request(reqwest::Error),
    ResponseRead(std::io::Error),
    ResponseTooLarge(usize),
}
impl HttpError {
    pub fn descriptor(&self) -> ErrorDescriptor {
        match self {
            Self::HeaderName(_) => errors::HTTP_HEADER_NAME,
            Self::HeaderValue(_) => errors::HTTP_HEADER_VALUE,
            Self::Body(_) => errors::HTTP_BODY,
            #[cfg(feature = "http-async")]
            Self::Request(_) => errors::HTTP_REQUEST,
            Self::ResponseRead(_) => errors::HTTP_RESPONSE_READ,
            Self::ResponseTooLarge(_) => errors::HTTP_RESPONSE_LIMIT,
        }
    }
    /// detail used by existing domain mappers to preserve their historical messages.
    pub fn detail(&self) -> String {
        match self {
            Self::HeaderName(error) => format!("invalid header name: {error}"),
            Self::HeaderValue(error) => format!("invalid header value: {error}"),
            Self::Body(error) => error.to_string(),
            #[cfg(feature = "http-async")]
            Self::Request(error) => error.to_string(),
            Self::ResponseRead(error) => error.to_string(),
            Self::ResponseTooLarge(max) => format!("response exceeded {max} bytes"),
        }
    }
}
impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let descriptor = self.descriptor();
        write!(
            f,
            "{} - {}: {}",
            descriptor.code,
            descriptor.summary,
            self.detail()
        )
    }
}
impl Error for HttpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::HeaderName(error) => Some(error),
            Self::HeaderValue(error) => Some(error),
            Self::Body(error) => Some(error),
            #[cfg(feature = "http-async")]
            Self::Request(error) => Some(error),
            Self::ResponseRead(error) => Some(error),
            Self::ResponseTooLarge(_) => None,
        }
    }
}
