use std::sync::Arc;

use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::preferences::{
    validate_alarm_volume, validate_block_orders, AestheticMode, BlockOrders, ColorPalette,
    ThemeMode, UserPreferences,
};
use crate::service::ports::PreferencesRepository;

#[derive(Debug, Clone, Default)]
pub struct UpdatePreferencesInput {
    pub aesthetic_mode: Option<AestheticMode>,
    pub color_palette: Option<ColorPalette>,
    pub theme_mode: Option<ThemeMode>,
    pub block_orders: Option<BlockOrders>,
    pub pomodoro_alarm_volume: Option<i16>,
    pub goal_group_by_area: Option<bool>,
}

pub struct PreferencesService {
    repo: Arc<dyn PreferencesRepository>,
    clock: Arc<dyn Clock>,
}

impl PreferencesService {
    pub fn new(repo: Arc<dyn PreferencesRepository>) -> Self {
        Self::with_clock(repo, Arc::new(SystemClock))
    }

    pub fn with_clock(repo: Arc<dyn PreferencesRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repo, clock }
    }

    pub async fn get_preferences(&self, user_id: Uuid) -> Result<UserPreferences, DomainError> {
        let now = self.clock.now_utc();
        match self.repo.get_preferences(user_id).await? {
            Some(prefs) => Ok(prefs),
            None => Ok(UserPreferences::default_for(user_id, now)),
        }
    }

    pub async fn update_preferences(
        &self,
        user_id: Uuid,
        input: UpdatePreferencesInput,
    ) -> Result<UserPreferences, DomainError> {
        let now = self.clock.now_utc();
        let mut prefs = self
            .repo
            .get_preferences(user_id)
            .await?
            .unwrap_or_else(|| UserPreferences::default_for(user_id, now));

        if let Some(mode) = input.aesthetic_mode {
            prefs.aesthetic_mode = mode;
        }
        if let Some(palette) = input.color_palette {
            prefs.color_palette = palette;
        }
        if let Some(theme) = input.theme_mode {
            prefs.theme_mode = theme;
        }
        if let Some(orders) = input.block_orders {
            prefs.block_orders = validate_block_orders(&orders)?;
        }
        if let Some(vol) = input.pomodoro_alarm_volume {
            prefs.pomodoro_alarm_volume = validate_alarm_volume(vol)?;
        }
        if let Some(group_by_area) = input.goal_group_by_area {
            prefs.goal_group_by_area = group_by_area;
        }

        prefs.updated_at = now;
        self.repo.upsert_preferences(&prefs).await
    }
}
