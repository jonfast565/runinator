use axum::{Json, http::StatusCode};
use runinator_compute::WorkflowValidationError;
use runinator_models::web::TaskResponse;

use crate::models::{ApiError, ApiResponse};

pub fn api_error(message: impl Into<String>) -> (StatusCode, Json<ApiResponse>) {
    api_error_status(StatusCode::INTERNAL_SERVER_ERROR, ApiError::new(message))
}

pub fn validation_error(
    err: &(dyn std::error::Error + 'static),
) -> (StatusCode, Json<ApiResponse>) {
    if let Some(workflow_err) = err.downcast_ref::<WorkflowValidationError>()
        && let Some(diagnostic) = workflow_err.type_diagnostic()
    {
        return api_error_status(
            StatusCode::BAD_REQUEST,
            ApiError {
                message: diagnostic.message.clone(),
                path: Some(diagnostic.path.clone()),
                expected: Some(diagnostic.expected.clone()),
                actual: Some(diagnostic.actual.clone()),
            },
        );
    }
    api_error_status(StatusCode::BAD_REQUEST, ApiError::new(err.to_string()))
}

pub(crate) fn api_error_status(
    status: StatusCode,
    error: ApiError,
) -> (StatusCode, Json<ApiResponse>) {
    (status, Json(ApiResponse::ApiError(error)))
}

pub fn not_found(message: impl Into<String>) -> (StatusCode, Json<ApiResponse>) {
    api_error_status(StatusCode::NOT_FOUND, ApiError::new(message))
}

pub fn bad_request(message: impl Into<String>) -> (StatusCode, Json<ApiResponse>) {
    api_error_status(StatusCode::BAD_REQUEST, ApiError::new(message))
}

pub fn task_response_success(message: impl Into<String>) -> (StatusCode, Json<ApiResponse>) {
    (
        StatusCode::OK,
        Json(ApiResponse::TaskResponse(TaskResponse {
            success: true,
            message: message.into(),
        })),
    )
}

/// Serialize a successful API payload using the shared response envelope.
pub fn json_success<T: serde::Serialize + ?Sized>(value: &T) -> (StatusCode, Json<ApiResponse>) {
    match serde_json::to_value(value) {
        Ok(value) => (StatusCode::OK, Json(ApiResponse::JsonValue(value.into()))),
        Err(error) => api_error(error.to_string()),
    }
}

#[cfg(test)]
#[path = "responses_tests.rs"]
mod tests;
