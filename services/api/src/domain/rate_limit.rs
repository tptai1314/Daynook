use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};

use crate::domain::clock::Clock;
use crate::domain::error::DomainError;

const MAX_TRACKED_KEYS: usize = 4_096;

#[derive(Debug, Clone)]
struct AttemptWindow {
    count: u32,
    expires_at: DateTime<Utc>,
}

/// Deterministic fixed-window attempt limiter protecting authentication flows
/// against brute-force password guessing and reset-email flooding.
pub struct AuthRateLimiter {
    clock: Arc<dyn Clock>,
    max_attempts: u32,
    window_secs: u64,
    windows: Mutex<HashMap<String, AttemptWindow>>,
}

impl AuthRateLimiter {
    pub fn new(clock: Arc<dyn Clock>, max_attempts: u32, window_secs: u64) -> Self {
        Self {
            clock,
            max_attempts: max_attempts.max(1),
            window_secs: window_secs.max(1),
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Verifies that `key` has not already exhausted its allowed attempts in the active window.
    pub fn check_allowed(&self, key: &str) -> Result<(), DomainError> {
        let now = self.clock.now_utc();
        let map = self.windows.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(entry) = map.get(key) {
            if entry.expires_at > now && entry.count >= self.max_attempts {
                let remaining = (entry.expires_at - now).num_seconds().max(1);
                let retry_after = u64::try_from(remaining).unwrap_or(1);
                return Err(Self::rate_limited_error(retry_after));
            }
        }
        Ok(())
    }

    /// Records a failed authentication attempt for `key`.
    pub fn record_failure(&self, key: &str) {
        let now = self.clock.now_utc();
        let window_dur = Duration::seconds(i64::try_from(self.window_secs).unwrap_or(60));
        let mut map = self.windows.lock().unwrap_or_else(|e| e.into_inner());

        if map.len() >= MAX_TRACKED_KEYS {
            map.retain(|_, v| v.expires_at > now);
        }

        match map.get_mut(key) {
            Some(entry) if entry.expires_at > now => {
                entry.count = entry.count.saturating_add(1);
            }
            _ => {
                map.insert(
                    key.to_string(),
                    AttemptWindow {
                        count: 1,
                        expires_at: now + window_dur,
                    },
                );
            }
        }
    }

    /// Checks and consumes 1 attempt immediately (used for forgot-password / reset-password).
    pub fn check_and_consume(&self, key: &str) -> Result<(), DomainError> {
        self.check_allowed(key)?;
        self.record_failure(key);
        Ok(())
    }

    /// Resets accumulated failed attempts after a successful login.
    pub fn clear(&self, key: &str) {
        let mut map = self.windows.lock().unwrap_or_else(|e| e.into_inner());
        map.remove(key);
    }

    fn rate_limited_error(retry_after_seconds: u64) -> DomainError {
        DomainError::TooManyRequests {
            message: format!(
                "Bạn đã thử quá nhiều lần. Vui lòng đợi {retry_after_seconds} giây rồi thử lại."
            ),
            retry_after_seconds,
        }
    }
}
