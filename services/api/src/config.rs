use std::env;
use std::fmt;

use thiserror::Error;

/// Fail-fast configuration errors surfaced at application startup.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Thiếu biến môi trường bắt buộc: {0}")]
    MissingEnv(&'static str),
    #[error("Giá trị biến môi trường không hợp lệ cho {name}: {reason}")]
    InvalidEnv { name: &'static str, reason: String },
}

/// Optional outbound SMTP configuration (Mailpit in local dev or production SMTP).
#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: String,
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field(
                "password",
                &self.password.as_ref().map(|_| "[REDACTED]"),
            )
            .field("from", &self.from)
            .finish()
    }
}

/// Typed application configuration loaded strictly from environment variables.
/// Sensitive fields are always redacted in `Debug` output.
#[derive(Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub api_host: String,
    pub api_port: u16,
    pub jwt_secret: String,
    pub jwt_refresh_secret: String,
    pub cookie_secure: bool,
    pub cors_origin: String,
    pub app_public_url: String,
    pub access_token_ttl_minutes: i64,
    pub refresh_token_ttl_days: i64,
    pub password_reset_ttl_minutes: i64,
    pub auth_rate_limit_max_attempts: u32,
    pub auth_rate_limit_window_secs: u64,
    pub smtp: Option<SmtpConfig>,
    pub feedback_webhook_url: Option<String>,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("database_url", &"[REDACTED]")
            .field("api_host", &self.api_host)
            .field("api_port", &self.api_port)
            .field("jwt_secret", &"[REDACTED]")
            .field("jwt_refresh_secret", &"[REDACTED]")
            .field("cookie_secure", &self.cookie_secure)
            .field("cors_origin", &self.cors_origin)
            .field("app_public_url", &self.app_public_url)
            .field("access_token_ttl_minutes", &self.access_token_ttl_minutes)
            .field("refresh_token_ttl_days", &self.refresh_token_ttl_days)
            .field(
                "password_reset_ttl_minutes",
                &self.password_reset_ttl_minutes,
            )
            .field(
                "auth_rate_limit_max_attempts",
                &self.auth_rate_limit_max_attempts,
            )
            .field(
                "auth_rate_limit_window_secs",
                &self.auth_rate_limit_window_secs,
            )
            .field("smtp", &self.smtp)
            .field(
                "feedback_webhook_url",
                &self.feedback_webhook_url.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

impl AppConfig {
    /// Load configuration from process environment variables, failing fast if any
    /// required setting is missing or malformed.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Internal lookup-based loader enabling isolated unit testing without mutating global env.
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let database_url = require_non_empty(&lookup, "DATABASE_URL")?;
        let jwt_secret = require_min_len(&lookup, "JWT_SECRET", 16)?;
        let jwt_refresh_secret = require_min_len(&lookup, "JWT_REFRESH_SECRET", 16)?;
        let cors_origin = require_non_empty(&lookup, "CORS_ORIGIN")?;

        let api_host = optional_non_empty(&lookup, "API_HOST")
            .unwrap_or_else(|| "0.0.0.0".to_string());
        let api_port = parse_optional_u16(&lookup, "API_PORT", 8080)?;
        let cookie_secure = parse_optional_bool(&lookup, "COOKIE_SECURE", false)?;
        let app_public_url = optional_non_empty(&lookup, "APP_PUBLIC_URL")
            .unwrap_or_else(|| cors_origin.clone());
        let auth_rate_limit_max_attempts =
            parse_optional_positive_u32(&lookup, "AUTH_RATE_LIMIT_MAX_ATTEMPTS", 5)?;
        let auth_rate_limit_window_secs =
            parse_optional_positive_u64(&lookup, "AUTH_RATE_LIMIT_WINDOW_SECS", 60)?;

        let smtp = match optional_non_empty(&lookup, "SMTP_HOST") {
            Some(host) => {
                let port = parse_optional_u16(&lookup, "SMTP_PORT", 1025)?;
                let username = optional_non_empty(&lookup, "SMTP_USERNAME");
                let password = optional_non_empty(&lookup, "SMTP_PASSWORD");
                let from = optional_non_empty(&lookup, "SMTP_FROM")
                    .unwrap_or_else(|| "Daynook <no-reply@daynook.local>".to_string());
                Some(SmtpConfig {
                    host,
                    port,
                    username,
                    password,
                    from,
                })
            }
            None => None,
        };

        let feedback_webhook_url = optional_non_empty(&lookup, "FEEDBACK_WEBHOOK_URL");

        Ok(Self {
            database_url,
            api_host,
            api_port,
            jwt_secret,
            jwt_refresh_secret,
            cookie_secure,
            cors_origin,
            app_public_url,
            access_token_ttl_minutes: 15,
            refresh_token_ttl_days: 14,
            password_reset_ttl_minutes: 30,
            auth_rate_limit_max_attempts,
            auth_rate_limit_window_secs,
            smtp,
            feedback_webhook_url,
        })
    }

    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.api_host, self.api_port)
    }
}

fn require_non_empty<F>(lookup: &F, name: &'static str) -> Result<String, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    match lookup(name) {
        Some(val) if !val.trim().is_empty() => Ok(val.trim().to_string()),
        _ => Err(ConfigError::MissingEnv(name)),
    }
}

fn require_min_len<F>(
    lookup: &F,
    name: &'static str,
    min_len: usize,
) -> Result<String, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    let val = require_non_empty(lookup, name)?;
    if val.len() < min_len {
        return Err(ConfigError::InvalidEnv {
            name,
            reason: format!("phải có độ dài tối thiểu {min_len} ký tự"),
        });
    }
    Ok(val)
}

fn optional_non_empty<F>(lookup: &F, name: &str) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    lookup(name)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn parse_optional_u16<F>(
    lookup: &F,
    name: &'static str,
    default: u16,
) -> Result<u16, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    match optional_non_empty(lookup, name) {
        Some(raw) => raw.parse::<u16>().map_err(|_| ConfigError::InvalidEnv {
            name,
            reason: "phải là số nguyên hợp lệ (0..65535)".to_string(),
        }),
        None => Ok(default),
    }
}

fn parse_optional_bool<F>(
    lookup: &F,
    name: &'static str,
    default: bool,
) -> Result<bool, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    match optional_non_empty(lookup, name) {
        Some(raw) => match raw.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(true),
            "false" | "0" => Ok(false),
            _ => Err(ConfigError::InvalidEnv {
                name,
                reason: "phải là true hoặc false".to_string(),
            }),
        },
        None => Ok(default),
    }
}

fn parse_optional_positive_u32<F>(
    lookup: &F,
    name: &'static str,
    default: u32,
) -> Result<u32, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    match optional_non_empty(lookup, name) {
        Some(raw) => match raw.parse::<u32>() {
            Ok(v) if v >= 1 => Ok(v),
            _ => Err(ConfigError::InvalidEnv {
                name,
                reason: "phải là số nguyên dương (>= 1)".to_string(),
            }),
        },
        None => Ok(default),
    }
}

fn parse_optional_positive_u64<F>(
    lookup: &F,
    name: &'static str,
    default: u64,
) -> Result<u64, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    match optional_non_empty(lookup, name) {
        Some(raw) => match raw.parse::<u64>() {
            Ok(v) if v >= 1 => Ok(v),
            _ => Err(ConfigError::InvalidEnv {
                name,
                reason: "phải là số nguyên dương (>= 1)".to_string(),
            }),
        },
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn base_env() -> HashMap<&'static str, String> {
        HashMap::from([
            (
                "DATABASE_URL",
                "postgres://user:pass@localhost:5432/daynook".to_string(),
            ),
            (
                "JWT_SECRET",
                "test_access_secret_value_32_chars".to_string(),
            ),
            (
                "JWT_REFRESH_SECRET",
                "test_refresh_secret_value_32_char".to_string(),
            ),
            ("CORS_ORIGIN", "http://localhost:3000".to_string()),
        ])
    }

    #[test]
    fn loads_valid_config_and_redacts_secrets_in_debug() {
        let mut env_map = base_env();
        env_map.insert("SMTP_HOST", "localhost".to_string());
        env_map.insert("SMTP_PASSWORD", "super_secret_smtp_pass".to_string());
        env_map.insert(
            "FEEDBACK_WEBHOOK_URL",
            "https://hooks.example.test/secret".to_string(),
        );

        let cfg = AppConfig::from_lookup(|k| env_map.get(k).cloned());
        assert!(cfg.is_ok());

        if let Ok(cfg) = cfg {
            let debug_output = format!("{cfg:?}");
            assert!(!debug_output.contains("test_access_secret_value_32_chars"));
            assert!(!debug_output.contains("test_refresh_secret_value_32_char"));
            assert!(!debug_output.contains("super_secret_smtp_pass"));
            assert!(!debug_output.contains("hooks.example.test/secret"));
            assert!(!debug_output.contains("postgres://user:pass"));
            assert!(debug_output.contains("[REDACTED]"));
        }
    }

    #[test]
    fn fails_fast_when_required_env_missing() {
        let mut env_map = base_env();
        env_map.remove("JWT_SECRET");

        let err = AppConfig::from_lookup(|k| env_map.get(k).cloned());
        assert!(matches!(err, Err(ConfigError::MissingEnv("JWT_SECRET"))));
    }

    #[test]
    fn fails_fast_when_secret_too_short() {
        let mut env_map = base_env();
        env_map.insert("JWT_SECRET", "short".to_string());

        let err = AppConfig::from_lookup(|k| env_map.get(k).cloned());
        assert!(matches!(
            err,
            Err(ConfigError::InvalidEnv {
                name: "JWT_SECRET",
                ..
            })
        ));
    }
}
