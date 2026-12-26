use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const DEFAULT_TIMEZONE: &str = "Asia/Ho_Chi_Minh";
pub const MIN_PASSWORD_LEN: usize = 8;
pub const MAX_PASSWORD_LEN: usize = 128;
pub const MAX_EMAIL_LEN: usize = 255;
pub const MAX_DISPLAY_NAME_LEN: usize = 100;
pub const MIN_RESET_TOKEN_LEN: usize = 16;

/// Persisted user entity (contains Argon2id password_hash; NEVER exposed directly in API responses).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub password_hash: String,
    pub display_name: String,
    pub timezone: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl User {
    pub fn to_profile(&self) -> UserProfile {
        UserProfile {
            id: self.id,
            email: self.email.clone(),
            display_name: self.display_name.clone(),
            timezone: self.timezone.clone(),
        }
    }
}

/// Safe public user profile matching OpenAPI `UserProfile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub timezone: String,
}

/// Persisted refresh token metadata (`token_hash` is SHA-256 hex of raw cookie value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshTokenRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl RefreshTokenRecord {
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.revoked_at.is_none() && self.expires_at > now
    }
}

/// Single-use password reset token metadata (30-minute TTL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordResetTokenRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl PasswordResetTokenRecord {
    pub fn is_usable(&self, now: DateTime<Utc>) -> bool {
        self.used_at.is_none() && self.expires_at > now
    }
}

/// JWT access token claims payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessTokenClaims {
    pub sub: Uuid,
    pub email: String,
    pub iat: usize,
    pub exp: usize,
}

/// Seed record for the 6 default Vietnamese life areas created on signup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultLifeAreaSeed {
    pub id: Uuid,
    pub name: &'static str,
    pub color_token: &'static str,
    pub icon: &'static str,
    pub is_default: bool,
    pub sort_order: i32,
}

/// Returns the 6 default Vietnamese life areas seeded for every new account.
pub fn default_life_areas() -> Vec<DefaultLifeAreaSeed> {
    vec![
        DefaultLifeAreaSeed {
            id: Uuid::new_v4(),
            name: "Sức khỏe",
            color_token: "emerald",
            icon: "heart-pulse",
            is_default: true,
            sort_order: 1,
        },
        DefaultLifeAreaSeed {
            id: Uuid::new_v4(),
            name: "Tài chính",
            color_token: "amber",
            icon: "wallet",
            is_default: true,
            sort_order: 2,
        },
        DefaultLifeAreaSeed {
            id: Uuid::new_v4(),
            name: "Sự nghiệp",
            color_token: "blue",
            icon: "briefcase",
            is_default: true,
            sort_order: 3,
        },
        DefaultLifeAreaSeed {
            id: Uuid::new_v4(),
            name: "Phát triển bản thân",
            color_token: "violet",
            icon: "sparkles",
            is_default: true,
            sort_order: 4,
        },
        DefaultLifeAreaSeed {
            id: Uuid::new_v4(),
            name: "Mối quan hệ",
            color_token: "rose",
            icon: "users",
            is_default: true,
            sort_order: 5,
        },
        DefaultLifeAreaSeed {
            id: Uuid::new_v4(),
            name: "Học tập",
            color_token: "teal",
            icon: "book-open",
            is_default: true,
            sort_order: 6,
        },
    ]
}

/// Default `user_preferences` created automatically on signup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultPreferencesSeed {
    pub aesthetic_mode: String,
    pub color_palette: String,
    pub theme_mode: String,
    pub block_orders: serde_json::Value,
    pub pomodoro_alarm_volume: i16,
    pub goal_group_by_area: bool,
}

impl Default for DefaultPreferencesSeed {
    fn default() -> Self {
        Self {
            aesthetic_mode: "hand-drawn".to_string(),
            color_palette: "bamboo-green".to_string(),
            theme_mode: "light".to_string(),
            block_orders: serde_json::json!({
                "today": ["up_next", "tasks", "daily_note"],
                "habits": ["summary", "grid", "charts"],
                "weekly": ["header", "days", "progress"],
                "yearly": ["vision", "ring", "months"]
            }),
            pomodoro_alarm_volume: 80,
            goal_group_by_area: true,
        }
    }
}

/// Validated input for registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedRegisterInput {
    pub email: String,
    pub password: String,
    pub display_name: String,
    pub timezone: String,
}

/// Validate and normalize email (trim + lowercase, max 255 chars, valid email syntax).
pub fn normalize_and_validate_email(raw: &str) -> Result<String, DomainError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Err(DomainError::single_field(
            "email",
            "Email không được để trống",
        ));
    }
    if normalized.len() > MAX_EMAIL_LEN {
        return Err(DomainError::single_field(
            "email",
            "Email không được vượt quá 255 ký tự",
        ));
    }
    if !is_valid_email_format(&normalized) {
        return Err(DomainError::single_field(
            "email",
            "Định dạng email không hợp lệ",
        ));
    }
    Ok(normalized)
}

/// Validate password length (8..=128 characters).
pub fn validate_password(raw: &str, field_name: &'static str) -> Result<(), DomainError> {
    let char_count = raw.chars().count();
    if char_count < MIN_PASSWORD_LEN {
        return Err(DomainError::single_field(
            field_name,
            "Mật khẩu phải có ít nhất 8 ký tự",
        ));
    }
    if char_count > MAX_PASSWORD_LEN {
        return Err(DomainError::single_field(
            field_name,
            "Mật khẩu không được vượt quá 128 ký tự",
        ));
    }
    Ok(())
}

/// Validate optional display name (trimmed, max 100 chars).
pub fn validate_display_name(raw: Option<&str>) -> Result<String, DomainError> {
    let trimmed = raw.unwrap_or("").trim().to_string();
    if trimmed.chars().count() > MAX_DISPLAY_NAME_LEN {
        return Err(DomainError::single_field(
            "display_name",
            "Tên hiển thị không được vượt quá 100 ký tự",
        ));
    }
    Ok(trimmed)
}

/// Validate IANA timezone string (defaults to `Asia/Ho_Chi_Minh` when omitted or blank).
pub fn validate_timezone(raw: Option<&str>) -> Result<String, DomainError> {
    let candidate = match raw {
        Some(tz) if !tz.trim().is_empty() => tz.trim(),
        _ => DEFAULT_TIMEZONE,
    };
    Tz::from_str(candidate).map_err(|_| {
        DomainError::single_field(
            "timezone",
            "Múi giờ không hợp lệ theo chuẩn IANA (ví dụ: Asia/Ho_Chi_Minh)",
        )
    })?;
    Ok(candidate.to_string())
}

/// Validate password reset token length.
pub fn validate_reset_token(token: &str) -> Result<String, DomainError> {
    let trimmed = token.trim();
    if trimmed.len() < MIN_RESET_TOKEN_LEN {
        return Err(DomainError::single_field(
            "token",
            "Mã đặt lại mật khẩu không hợp lệ hoặc đã hết hạn",
        ));
    }
    Ok(trimmed.to_string())
}

/// Aggregate registration field validation so callers receive all field errors at once.
pub fn validate_register_input(
    email: &str,
    password: &str,
    display_name: Option<&str>,
    timezone: Option<&str>,
) -> Result<ValidatedRegisterInput, DomainError> {
    let mut field_errors = BTreeMap::new();

    let valid_email = match normalize_and_validate_email(email) {
        Ok(v) => Some(v),
        Err(DomainError::Validation {
            field_errors: fe, ..
        }) => {
            field_errors.extend(fe);
            None
        }
        Err(other) => return Err(other),
    };

    if let Err(DomainError::Validation {
        field_errors: fe, ..
    }) = validate_password(password, "password")
    {
        field_errors.extend(fe);
    }

    let valid_display_name = match validate_display_name(display_name) {
        Ok(v) => Some(v),
        Err(DomainError::Validation {
            field_errors: fe, ..
        }) => {
            field_errors.extend(fe);
            None
        }
        Err(other) => return Err(other),
    };

    let valid_timezone = match validate_timezone(timezone) {
        Ok(v) => Some(v),
        Err(DomainError::Validation {
            field_errors: fe, ..
        }) => {
            field_errors.extend(fe);
            None
        }
        Err(other) => return Err(other),
    };

    if !field_errors.is_empty() {
        return Err(DomainError::validation(
            "Thông tin đăng ký chưa hợp lệ. Vui lòng kiểm tra lại các trường bên dưới.",
            field_errors,
        ));
    }

    Ok(ValidatedRegisterInput {
        email: valid_email.unwrap_or_default(),
        password: password.to_string(),
        display_name: valid_display_name.unwrap_or_default(),
        timezone: valid_timezone.unwrap_or_else(|| DEFAULT_TIMEZONE.to_string()),
    })
}

fn is_valid_email_format(email: &str) -> bool {
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = email.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    if local.is_empty() || local.len() > 64 || domain.len() < 3 {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return false;
    }
    let labels_valid = domain.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    let tld_valid = domain
        .rsplit('.')
        .next()
        .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()));

    labels_valid && tld_valid
}
