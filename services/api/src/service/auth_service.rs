use std::sync::Arc;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::Duration;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::RngCore;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::config::AppConfig;
use crate::domain::auth::{
    default_life_areas, normalize_and_validate_email, validate_password, validate_register_input,
    validate_reset_token, AccessTokenClaims, DefaultPreferencesSeed, PasswordResetTokenRecord,
    RefreshTokenRecord, User, UserProfile,
};
use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::rate_limit::AuthRateLimiter;
use crate::service::ports::{EmailNotifier, UserRepository};

#[derive(Clone)]
pub struct AuthSettings {
    pub jwt_secret: String,
    pub jwt_refresh_secret: String,
    pub access_token_ttl_minutes: i64,
    pub refresh_token_ttl_days: i64,
    pub password_reset_ttl_minutes: i64,
    pub app_public_url: String,
    pub rate_limit_max_attempts: u32,
    pub rate_limit_window_secs: u64,
}

impl From<&AppConfig> for AuthSettings {
    fn from(cfg: &AppConfig) -> Self {
        Self {
            jwt_secret: cfg.jwt_secret.clone(),
            jwt_refresh_secret: cfg.jwt_refresh_secret.clone(),
            access_token_ttl_minutes: cfg.access_token_ttl_minutes,
            refresh_token_ttl_days: cfg.refresh_token_ttl_days,
            password_reset_ttl_minutes: cfg.password_reset_ttl_minutes,
            app_public_url: cfg.app_public_url.trim_end_matches('/').to_string(),
            rate_limit_max_attempts: cfg.auth_rate_limit_max_attempts,
            rate_limit_window_secs: cfg.auth_rate_limit_window_secs,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Clone)]
pub struct AuthSession {
    pub profile: UserProfile,
    pub tokens: AuthTokens,
}

pub struct AuthService {
    user_repo: Arc<dyn UserRepository>,
    email_notifier: Arc<dyn EmailNotifier>,
    clock: Arc<dyn Clock>,
    rate_limiter: Arc<AuthRateLimiter>,
    settings: AuthSettings,
}

impl AuthService {
    pub fn new(
        user_repo: Arc<dyn UserRepository>,
        email_notifier: Arc<dyn EmailNotifier>,
        settings: AuthSettings,
    ) -> Self {
        Self::with_clock(user_repo, email_notifier, Arc::new(SystemClock), settings)
    }

    pub fn with_clock(
        user_repo: Arc<dyn UserRepository>,
        email_notifier: Arc<dyn EmailNotifier>,
        clock: Arc<dyn Clock>,
        settings: AuthSettings,
    ) -> Self {
        let rate_limiter = Arc::new(AuthRateLimiter::new(
            Arc::clone(&clock),
            settings.rate_limit_max_attempts,
            settings.rate_limit_window_secs,
        ));
        Self {
            user_repo,
            email_notifier,
            clock,
            rate_limiter,
            settings,
        }
    }

    pub fn rate_limiter(&self) -> &Arc<AuthRateLimiter> {
        &self.rate_limiter
    }

    pub async fn register(
        &self,
        email: &str,
        password: &str,
        display_name: Option<&str>,
        timezone: Option<&str>,
    ) -> Result<AuthSession, DomainError> {
        let validated = validate_register_input(email, password, display_name, timezone)?;

        if self.user_repo.find_by_email(&validated.email).await?.is_some() {
            return Err(DomainError::Conflict(
                "Email này đã được sử dụng cho một tài khoản khác".to_string(),
            ));
        }

        let password_hash = hash_password(&validated.password)?;
        let now = self.clock.now_utc();
        let user = User {
            id: Uuid::new_v4(),
            email: validated.email,
            password_hash,
            display_name: validated.display_name,
            timezone: validated.timezone,
            created_at: now,
            updated_at: now,
        };

        let default_prefs = DefaultPreferencesSeed::default();
        let default_areas = default_life_areas();

        let created = self
            .user_repo
            .create_user_with_zero_setup(&user, &default_prefs, &default_areas)
            .await?;

        let tokens = self.issue_tokens_for_user(&created).await?;
        Ok(AuthSession {
            profile: created.to_profile(),
            tokens,
        })
    }

    pub async fn login(&self, email: &str, password: &str) -> Result<AuthSession, DomainError> {
        let normalized_email = normalize_and_validate_email(email)?;
        if password.is_empty() {
            return Err(DomainError::single_field(
                "password",
                "Mật khẩu không được để trống",
            ));
        }

        let rate_key = format!("login:{normalized_email}");
        self.rate_limiter.check_allowed(&rate_key)?;

        let Some(user) = self.user_repo.find_by_email(&normalized_email).await? else {
            self.rate_limiter.record_failure(&rate_key);
            return Err(DomainError::Unauthorized(
                "Email hoặc mật khẩu không chính xác".to_string(),
            ));
        };

        if let Err(err) = verify_password(password, &user.password_hash) {
            self.rate_limiter.record_failure(&rate_key);
            return Err(err);
        }

        self.rate_limiter.clear(&rate_key);

        let tokens = self.issue_tokens_for_user(&user).await?;
        Ok(AuthSession {
            profile: user.to_profile(),
            tokens,
        })
    }

    pub async fn refresh(&self, raw_refresh_token: &str) -> Result<AuthTokens, DomainError> {
        if raw_refresh_token.trim().is_empty() {
            return Err(DomainError::Unauthorized(
                "Phiên đăng nhập không hợp lệ. Vui lòng đăng nhập lại.".to_string(),
            ));
        }

        let token_hash = self.hash_refresh_token(raw_refresh_token);
        let now = self.clock.now_utc();

        let record = self
            .user_repo
            .find_refresh_token_by_hash(&token_hash)
            .await?
            .ok_or_else(|| {
                DomainError::Unauthorized(
                    "Phiên đăng nhập đã hết hạn hoặc bị thu hồi. Vui lòng đăng nhập lại."
                        .to_string(),
                )
            })?;

        if !record.is_active(now) {
            if record.revoked_at.is_some() {
                // Defensive reuse detection: revoke all sessions for this user.
                self.user_repo
                    .revoke_all_user_refresh_tokens(record.user_id, now)
                    .await?;
            }
            return Err(DomainError::Unauthorized(
                "Phiên đăng nhập đã hết hạn. Vui lòng đăng nhập lại.".to_string(),
            ));
        }

        let user = self
            .user_repo
            .find_by_id(record.user_id)
            .await?
            .ok_or_else(|| {
                DomainError::Unauthorized(
                    "Tài khoản không tồn tại hoặc đã bị vô hiệu hóa".to_string(),
                )
            })?;

        self.user_repo
            .revoke_refresh_token(&token_hash, now)
            .await?;

        self.issue_tokens_for_user(&user).await
    }

    pub async fn logout(&self, raw_refresh_token: Option<&str>) -> Result<(), DomainError> {
        if let Some(raw) = raw_refresh_token {
            if !raw.trim().is_empty() {
                let token_hash = self.hash_refresh_token(raw);
                self.user_repo
                    .revoke_refresh_token(&token_hash, self.clock.now_utc())
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfile, DomainError> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("Phiên đăng nhập không hợp lệ".to_string()))?;
        Ok(user.to_profile())
    }

    pub async fn change_password(
        &self,
        user_id: Uuid,
        current_password: &str,
        new_password: &str,
    ) -> Result<AuthTokens, DomainError> {
        if current_password.is_empty() {
            return Err(DomainError::single_field(
                "current_password",
                "Vui lòng nhập mật khẩu hiện tại",
            ));
        }
        validate_password(new_password, "new_password")?;

        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("Phiên đăng nhập không hợp lệ".to_string()))?;

        verify_password(current_password, &user.password_hash).map_err(|_| {
            DomainError::Unauthorized("Mật khẩu hiện tại không chính xác".to_string())
        })?;

        let new_hash = hash_password(new_password)?;
        let now = self.clock.now_utc();

        self.user_repo
            .update_password_hash(user.id, &new_hash, now)
            .await?;
        self.user_repo
            .revoke_all_user_refresh_tokens(user.id, now)
            .await?;

        self.issue_tokens_for_user(&user).await
    }

    pub async fn forgot_password(&self, email: &str) -> Result<(), DomainError> {
        let normalized_email = normalize_and_validate_email(email)?;
        let rate_key = format!("forgot:{normalized_email}");
        self.rate_limiter.check_and_consume(&rate_key)?;

        let Some(user) = self.user_repo.find_by_email(&normalized_email).await? else {
            // Always succeed generically to avoid email enumeration.
            return Ok(());
        };

        let raw_token = generate_secure_hex_token();
        let token_hash = sha256_hex(&raw_token);
        let now = self.clock.now_utc();

        let record = PasswordResetTokenRecord {
            id: Uuid::new_v4(),
            user_id: user.id,
            token_hash,
            expires_at: now + Duration::minutes(self.settings.password_reset_ttl_minutes),
            used_at: None,
            created_at: now,
        };

        self.user_repo.store_password_reset_token(&record).await?;

        let reset_link = format!(
            "{}/reset-password?token={}",
            self.settings.app_public_url, raw_token
        );

        if let Err(err) = self
            .email_notifier
            .send_password_reset_email(&user.email, &reset_link)
            .await
        {
            // Explicit handling: log failure without leaking token or email existence.
            tracing::warn!(error = %err, "Không thể gửi email đặt lại mật khẩu");
        }

        Ok(())
    }

    pub async fn reset_password(
        &self,
        raw_token: &str,
        new_password: &str,
    ) -> Result<(), DomainError> {
        let valid_token = validate_reset_token(raw_token)?;
        validate_password(new_password, "new_password")?;

        let token_hash = sha256_hex(&valid_token);
        let rate_key = format!("reset:{}", &token_hash[..16]);
        self.rate_limiter.check_allowed(&rate_key)?;

        let now = self.clock.now_utc();

        let Some(record) = self
            .user_repo
            .find_password_reset_token_by_hash(&token_hash)
            .await?
        else {
            self.rate_limiter.record_failure(&rate_key);
            return Err(DomainError::single_field(
                "token",
                "Liên kết đặt lại mật khẩu không hợp lệ hoặc đã hết hạn",
            ));
        };

        if !record.is_usable(now) {
            self.rate_limiter.record_failure(&rate_key);
            return Err(DomainError::single_field(
                "token",
                "Liên kết đặt lại mật khẩu đã hết hạn hoặc đã được sử dụng",
            ));
        }

        let new_hash = hash_password(new_password)?;
        self.user_repo
            .update_password_hash(record.user_id, &new_hash, now)
            .await?;
        self.user_repo
            .mark_password_reset_token_used(record.id, now)
            .await?;
        self.user_repo
            .revoke_all_user_refresh_tokens(record.user_id, now)
            .await?;

        Ok(())
    }

    pub fn verify_access_token(&self, token: &str) -> Result<AccessTokenClaims, DomainError> {
        let mut validation = Validation::new(Algorithm::HS256);
        // Validate `exp` explicitly against our injected Clock so expiration is deterministic in tests.
        validation.validate_exp = false;

        let claims = decode::<AccessTokenClaims>(
            token,
            &DecodingKey::from_secret(self.settings.jwt_secret.as_bytes()),
            &validation,
        )
        .map(|data| data.claims)
        .map_err(|_| {
            DomainError::Unauthorized(
                "Phiên đăng nhập không hợp lệ hoặc đã hết hạn".to_string(),
            )
        })?;

        let now_ts = usize::try_from(self.clock.now_utc().timestamp().max(0)).unwrap_or(0);
        if claims.exp <= now_ts {
            return Err(DomainError::Unauthorized(
                "Phiên đăng nhập không hợp lệ hoặc đã hết hạn".to_string(),
            ));
        }

        Ok(claims)
    }

    async fn issue_tokens_for_user(&self, user: &User) -> Result<AuthTokens, DomainError> {
        let now = self.clock.now_utc();
        let exp = now + Duration::minutes(self.settings.access_token_ttl_minutes);

        let claims = AccessTokenClaims {
            sub: user.id,
            email: user.email.clone(),
            iat: usize::try_from(now.timestamp().max(0)).unwrap_or(0),
            exp: usize::try_from(exp.timestamp().max(0)).unwrap_or(0),
        };

        let access_token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(self.settings.jwt_secret.as_bytes()),
        )
        .map_err(|e| DomainError::Infrastructure(format!("JWT encode error: {e}")))?;

        let raw_refresh_token = generate_secure_hex_token();
        let refresh_hash = self.hash_refresh_token(&raw_refresh_token);

        let refresh_record = RefreshTokenRecord {
            id: Uuid::new_v4(),
            user_id: user.id,
            token_hash: refresh_hash,
            expires_at: now + Duration::days(self.settings.refresh_token_ttl_days),
            revoked_at: None,
            created_at: now,
        };

        self.user_repo.store_refresh_token(&refresh_record).await?;

        Ok(AuthTokens {
            access_token,
            refresh_token: raw_refresh_token,
        })
    }

    fn hash_refresh_token(&self, raw_token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.settings.jwt_refresh_secret.as_bytes());
        hasher.update(b":");
        hasher.update(raw_token.as_bytes());
        hex::encode(hasher.finalize())
    }
}

fn hash_password(password: &str) -> Result<String, DomainError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| DomainError::Infrastructure(format!("Argon2 hash error: {e}")))
}

fn verify_password(password: &str, hash: &str) -> Result<(), DomainError> {
    let parsed_hash = PasswordHash::new(hash)
        .map_err(|e| DomainError::Infrastructure(format!("Stored password hash invalid: {e}")))?;
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .map_err(|_| {
            DomainError::Unauthorized("Email hoặc mật khẩu không chính xác".to_string())
        })
}

fn generate_secure_hex_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}
