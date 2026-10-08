//! HTTP extractors that make type-owned validation mandatory at JSON ingress.

use axum::{
    Json,
    extract::{FromRequest, OptionalFromRequest, Request},
    http::StatusCode,
};
use runinator_models::value::Value;
use runinator_platform::validation::Validate;
use runinator_platform::validation::dynamic_value;
use serde::de::DeserializeOwned;

use crate::{
    models::{ApiError, ApiResponse},
    responses::{api_error_status, bad_request},
};

/// A JSON body that has both deserialized successfully and passed its type's [`Validate`] rules.
#[derive(Debug, Clone, Copy)]
pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = (StatusCode, Json<ApiResponse>);

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(raw) = <Json<serde_json::Value> as FromRequest<S>>::from_request(request, state)
            .await
            .map_err(|rejection| rejection_reply(rejection.body_text()))?;
        Self::from_value(raw)
    }
}

impl<S, T> OptionalFromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = (StatusCode, Json<ApiResponse>);

    async fn from_request(request: Request, state: &S) -> Result<Option<Self>, Self::Rejection> {
        let value =
            <Json<serde_json::Value> as OptionalFromRequest<S>>::from_request(request, state)
                .await
                .map_err(|rejection| rejection_reply(rejection.body_text()))?;
        let Some(Json(raw)) = value else {
            return Ok(None);
        };
        Self::from_value(raw).map(Some)
    }
}

impl<T: DeserializeOwned + Validate> ValidatedJson<T> {
    fn from_value(raw: serde_json::Value) -> Result<Self, (StatusCode, Json<ApiResponse>)> {
        dynamic_value("payload", &Value::from(raw.clone())).map_err(validation_reply)?;
        let value: T =
            serde_json::from_value(raw).map_err(|error| rejection_reply(error.to_string()))?;
        value.validate().map_err(validation_reply)?;
        Ok(Self(value))
    }
}

fn validation_reply(
    error: runinator_platform::validation::ValidationError,
) -> (StatusCode, Json<ApiResponse>) {
    api_error_status(
        StatusCode::BAD_REQUEST,
        ApiError {
            message: error.message,
            path: Some(error.path),
            expected: None,
            actual: None,
        },
    )
}

fn rejection_reply(message: String) -> (StatusCode, Json<ApiResponse>) {
    bad_request(message)
}

#[cfg(test)]
#[path = "validation_tests.rs"]
mod tests;
