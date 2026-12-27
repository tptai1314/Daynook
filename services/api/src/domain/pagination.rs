use serde::{Deserialize, Serialize};

use crate::domain::error::DomainError;

pub const DEFAULT_PAGE_LIMIT: u32 = 50;
pub const MAX_PAGE_LIMIT: u32 = 100;

/// Validated, server-clamped pagination parameters for list endpoints that can grow over time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaginationParams {
    pub limit: u32,
    pub offset: u32,
}

impl Default for PaginationParams {
    fn default() -> Self {
        Self {
            limit: DEFAULT_PAGE_LIMIT,
            offset: 0,
        }
    }
}

impl PaginationParams {
    /// Validates `limit >= 1` and clamps any larger requested size down to `MAX_PAGE_LIMIT`
    /// so clients can never request unbounded result sets.
    pub fn from_optional(
        raw_limit: Option<u32>,
        raw_offset: Option<u32>,
    ) -> Result<Self, DomainError> {
        let limit = match raw_limit {
            None => DEFAULT_PAGE_LIMIT,
            Some(0) => {
                return Err(DomainError::single_field(
                    "limit",
                    "Kích thước trang (limit) phải lớn hơn hoặc bằng 1",
                ));
            }
            Some(requested) => requested.min(MAX_PAGE_LIMIT),
        };

        Ok(Self {
            limit,
            offset: raw_offset.unwrap_or(0),
        })
    }
}

/// Generic paginated slice returned by repositories/services alongside total row count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub limit: u32,
    pub offset: u32,
}
