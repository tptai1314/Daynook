use std::collections::BTreeMap;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::domain::error::DomainError;

/// Standardized Vietnamese error response matching `ErrorResponse` in `shared/contracts/openapi.yaml`.
#[derive(Debug, Serialize)]
pub struct ErrorResponseBody {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_errors: Option<BTreeMap<String, String>>,
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    body: ErrorResponseBody,
}

impl ApiError {
    pub fn csrf_missing() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            body: ErrorResponseBody {
                code: "CSRF_HEADER_REQUIRED",
                message: "Yêu cầu bị từ chối vì thiếu tiêu đề bảo mật hợp lệ.".to_string(),
                field_errors: None,
            },
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            body: ErrorResponseBody {
                code: "BAD_REQUEST",
                message: message.into(),
                field_errors: None,
            },
        }
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::Validation {
                message,
                field_errors,
            } => Self {
                status: StatusCode::BAD_REQUEST,
                body: ErrorResponseBody {
                    code: "VALIDATION_ERROR",
                    message,
                    field_errors: if field_errors.is_empty() {
                        None
                    } else {
                        Some(field_errors)
                    },
                },
            },
            DomainError::Unauthorized(message) => Self {
                status: StatusCode::UNAUTHORIZED,
                body: ErrorResponseBody {
                    code: "UNAUTHORIZED",
                    message,
                    field_errors: None,
                },
            },
            DomainError::Forbidden(message) => Self {
                status: StatusCode::FORBIDDEN,
                body: ErrorResponseBody {
                    code: "FORBIDDEN",
                    message,
                    field_errors: None,
                },
            },
            DomainError::NotFound(message) => Self {
                status: StatusCode::NOT_FOUND,
                body: ErrorResponseBody {
                    code: "NOT_FOUND",
                    message,
                    field_errors: None,
                },
            },
            DomainError::Conflict(message) => Self {
                status: StatusCode::CONFLICT,
                body: ErrorResponseBody {
                    code: "CONFLICT",
                    message,
                    field_errors: None,
                },
            },
            DomainError::Infrastructure(internal_detail) => {
                // Log internal error internally without leaking stack traces or DB internals to clients.
                tracing::error!(error = %internal_detail, "Internal infrastructure error");
                Self {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    body: ErrorResponseBody {
                        code: "INTERNAL_ERROR",
                        message: "Đã xảy ra lỗi hệ thống. Vui lòng thử lại sau.".to_string(),
                        field_errors: None,
                    },
                }
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}
