use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::audio::{AudioCategory, AudioSourceType, AudioTrack, FavoriteAudio};
use crate::domain::error::DomainError;
use crate::domain::preferences::{
    AestheticMode, BlockOrders, ColorPalette, ThemeMode, UserPreferences,
};
use crate::service::ports::{AudioRepository, PreferencesRepository};

pub struct PgPreferencesAudioRepo {
    pool: PgPool,
}

impl PgPreferencesAudioRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn map_preferences_row(row: &sqlx::postgres::PgRow) -> Result<UserPreferences, DomainError> {
    let aesthetic_raw: String = row
        .try_get("aesthetic_mode")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let palette_raw: String = row
        .try_get("color_palette")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let theme_raw: String = row
        .try_get("theme_mode")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let blocks_val: Value = row
        .try_get("block_orders")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;

    let block_orders: BlockOrders = serde_json::from_value(blocks_val).unwrap_or_default();

    Ok(UserPreferences {
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        aesthetic_mode: AestheticMode::parse(&aesthetic_raw)?,
        color_palette: ColorPalette::parse(&palette_raw)?,
        theme_mode: ThemeMode::parse(&theme_raw)?,
        block_orders,
        pomodoro_alarm_volume: row
            .try_get("pomodoro_alarm_volume")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        goal_group_by_area: row
            .try_get("goal_group_by_area")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

#[async_trait]
impl PreferencesRepository for PgPreferencesAudioRepo {
    async fn get_preferences(&self, user_id: Uuid) -> Result<Option<UserPreferences>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT user_id, aesthetic_mode, color_palette, theme_mode, block_orders,
                   pomodoro_alarm_volume, goal_group_by_area, updated_at
            FROM user_preferences
            WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi đọc tùy chọn người dùng: {e}")))?;

        match row {
            Some(r) => Ok(Some(map_preferences_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn upsert_preferences(
        &self,
        prefs: &UserPreferences,
    ) -> Result<UserPreferences, DomainError> {
        let blocks_json = serde_json::to_value(&prefs.block_orders)
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tuần tự hóa block_orders: {e}")))?;

        let row = sqlx::query(
            r#"
            INSERT INTO user_preferences (
                user_id, aesthetic_mode, color_palette, theme_mode, block_orders,
                pomodoro_alarm_volume, goal_group_by_area, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (user_id)
            DO UPDATE SET
                aesthetic_mode = EXCLUDED.aesthetic_mode,
                color_palette = EXCLUDED.color_palette,
                theme_mode = EXCLUDED.theme_mode,
                block_orders = EXCLUDED.block_orders,
                pomodoro_alarm_volume = EXCLUDED.pomodoro_alarm_volume,
                goal_group_by_area = EXCLUDED.goal_group_by_area,
                updated_at = EXCLUDED.updated_at,
                sync_seq = nextval('global_sync_seq')
            RETURNING user_id, aesthetic_mode, color_palette, theme_mode, block_orders,
                      pomodoro_alarm_volume, goal_group_by_area, updated_at
            "#,
        )
        .bind(prefs.user_id)
        .bind(prefs.aesthetic_mode.as_str())
        .bind(prefs.color_palette.as_str())
        .bind(prefs.theme_mode.as_str())
        .bind(blocks_json)
        .bind(prefs.pomodoro_alarm_volume)
        .bind(prefs.goal_group_by_area)
        .bind(prefs.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi lưu tùy chọn người dùng: {e}")))?;

        map_preferences_row(&row)
    }
}

fn map_track_row(row: &sqlx::postgres::PgRow) -> Result<AudioTrack, DomainError> {
    let cat_raw: String = row
        .try_get("category")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    Ok(AudioTrack {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        artist: row
            .try_get("artist")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        category: AudioCategory::parse(&cat_raw)?,
        stream_url: row
            .try_get("stream_url")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        duration_seconds: row
            .try_get("duration_seconds")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        sort_order: row
            .try_get("sort_order")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

fn map_favorite_row(row: &sqlx::postgres::PgRow) -> Result<FavoriteAudio, DomainError> {
    let src_raw: String = row
        .try_get("source_type")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    Ok(FavoriteAudio {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        source_type: AudioSourceType::parse(&src_raw)?,
        audio_track_id: row
            .try_get("audio_track_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        youtube_url: row
            .try_get("youtube_url")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        custom_title: row
            .try_get("custom_title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        deleted_at: row
            .try_get("deleted_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

#[async_trait]
impl AudioRepository for PgPreferencesAudioRepo {
    async fn list_builtin_tracks(&self) -> Result<Vec<AudioTrack>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, title, artist, category, stream_url, duration_seconds, sort_order
            FROM audio_tracks
            ORDER BY sort_order ASC, title ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải danh sách nhạc nền: {e}")))?;

        rows.iter().map(map_track_row).collect()
    }

    async fn find_builtin_track_by_id(
        &self,
        track_id: Uuid,
    ) -> Result<Option<AudioTrack>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, title, artist, category, stream_url, duration_seconds, sort_order
            FROM audio_tracks
            WHERE id = $1
            "#,
        )
        .bind(track_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tìm bài hát tích hợp: {e}")))?;

        match row {
            Some(r) => Ok(Some(map_track_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_favorite_audios(&self, user_id: Uuid) -> Result<Vec<FavoriteAudio>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, source_type, audio_track_id, youtube_url, custom_title,
                   created_at, updated_at, deleted_at
            FROM favorite_audios
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY created_at DESC, id DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải danh sách nhạc yêu thích: {e}")))?;

        rows.iter().map(map_favorite_row).collect()
    }

    async fn create_favorite_audio(
        &self,
        favorite: &FavoriteAudio,
    ) -> Result<FavoriteAudio, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO favorite_audios (
                id, user_id, source_type, audio_track_id, youtube_url, custom_title,
                created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, user_id, source_type, audio_track_id, youtube_url, custom_title,
                      created_at, updated_at, deleted_at
            "#,
        )
        .bind(favorite.id)
        .bind(favorite.user_id)
        .bind(favorite.source_type.as_str())
        .bind(favorite.audio_track_id)
        .bind(&favorite.youtube_url)
        .bind(&favorite.custom_title)
        .bind(favorite.created_at)
        .bind(favorite.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi lưu bài hát yêu thích: {e}")))?;

        map_favorite_row(&row)
    }

    async fn soft_delete_favorite_audio(
        &self,
        user_id: Uuid,
        favorite_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let res = sqlx::query(
            r#"
            UPDATE favorite_audios
            SET deleted_at = $3,
                updated_at = $3,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(favorite_id)
        .bind(user_id)
        .bind(deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi xóa bài hát yêu thích: {e}")))?;

        Ok(res.rows_affected() > 0)
    }
}
