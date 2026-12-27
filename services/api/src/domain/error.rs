use std::collections::BTreeMap;

use thiserror::Error;

/// Pure domain error hierarchy (zero dependency on Axum, SQLx, or HTTP details).
/// Clearly distinguishes validation/business/auth/rate-limit failures from internal infrastructure errors.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("{message}")]
    Validation {
        message: String,
        field_errors: BTreeMap<String, String>,
    },

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("{message}")]
    TooManyRequests {
        message: String,
        retry_after_seconds: u64,
    },

    #[error("Lỗi hệ thống nội bộ: {0}")]
    Infrastructure(String),
}

impl DomainError {
    pub fn validation(
        message: impl Into<String>,
        field_errors: BTreeMap<String, String>,
    ) -> Self {
        Self::Validation {
            message: message.into(),
            field_errors,
        }
    }

    pub fn single_field(field: impl Into<String>, error: impl Into<String>) -> Self {
        let mut field_errors = BTreeMap::new();
        let error_str = error.into();
        field_errors.insert(field.into(), error_str.clone());
        Self::Validation {
            message: error_str,
            field_errors,
        }
    }
}
